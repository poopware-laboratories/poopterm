"""ios/ports/fetch.py: the iOS ports' sources come from pinned archives,
checked against their SHA-256 and unpacked as data only."""
import hashlib
import importlib.util
import io
import re
import tarfile
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).parents[1]
SPEC = importlib.util.spec_from_file_location('ios_ports_fetch', ROOT / 'ios/ports/fetch.py')
fetch = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(fetch)

SHA = 'a' * 64


def archive(members, compression='gz'):
    """A tar archive holding `members`: name -> bytes, or a TarInfo to add as is."""
    buffer = io.BytesIO()
    with tarfile.open(fileobj=buffer, mode=f'w:{compression}') as tar:
        for name, content in members.items():
            if isinstance(content, tarfile.TarInfo):
                tar.addfile(content)
                continue
            info = tarfile.TarInfo(name)
            info.size = len(content)
            tar.addfile(info, io.BytesIO(content))
    return buffer.getvalue()


def sha256(data):
    return hashlib.sha256(data).hexdigest()


class Parse(unittest.TestCase):
    def test_reads_directory_checksum_and_url_skipping_comments_and_blanks(self):
        text = f'# heading\n\nawk {SHA} https://example.invalid/awk.tar.gz  # trailing note\n'
        self.assertEqual(fetch.parse(text), [('awk', SHA, 'https://example.invalid/awk.tar.gz')])

    def test_keeps_the_order_of_the_file(self):
        text = f'b {SHA} https://x.invalid/b.tgz\na {"b" * 64} https://x.invalid/a.tgz\n'
        self.assertEqual([source[0] for source in fetch.parse(text)], ['b', 'a'])

    def test_rejects_a_line_with_a_missing_field(self):
        with self.assertRaisesRegex(ValueError, 'line 2: expected'):
            fetch.parse(f'# x\nawk {SHA}\n')

    def test_rejects_a_line_with_an_extra_field(self):
        with self.assertRaisesRegex(ValueError, 'line 1: expected'):
            fetch.parse(f'awk {SHA} https://x.invalid/a.tgz extra\n')

    def test_rejects_folder_names_that_leave_the_ports_folder(self):
        for name in ['..', '../evil', 'a/b', '.hidden', '/abs']:
            with self.subTest(name=name), self.assertRaisesRegex(ValueError, 'plain folder name'):
                fetch.parse(f'{name} {SHA} https://x.invalid/a.tgz\n')

    def test_rejects_checksums_that_are_not_sha256_hex(self):
        for value in ['a' * 63, 'a' * 65, 'A' * 64, 'g' * 64, '-']:
            with self.subTest(value=value), self.assertRaisesRegex(ValueError, 'SHA-256'):
                fetch.parse(f'awk {value} https://x.invalid/a.tgz\n')

    def test_rejects_urls_that_are_not_https(self):
        for url in ['http://x.invalid/a.tgz', 'file:///etc/passwd', 'ftp://x.invalid/a.tgz']:
            with self.subTest(url=url), self.assertRaisesRegex(ValueError, 'not an https URL'):
                fetch.parse(f'awk {SHA} {url}\n')

    def test_rejects_a_folder_listed_twice(self):
        with self.assertRaisesRegex(ValueError, 'line 2: awk is listed twice'):
            fetch.parse(f'awk {SHA} https://x.invalid/a.tgz\nawk {SHA} https://x.invalid/b.tgz\n')


class SourcesFile(unittest.TestCase):
    """The checked-in list: every folder the build scripts read is in it."""

    def setUp(self):
        self.sources = fetch.parse((ROOT / 'ios/ports/sources').read_text())
        self.directories = {source[0] for source in self.sources}

    def test_parses(self):
        self.assertGreater(len(self.sources), 30)

    def test_lists_each_folder_of_apples_commands(self):
        script = (ROOT / 'ios/commands/build.sh').read_text()
        folders = set(re.findall(r'(?m)^[\w-]+:([\w-]+)/', script))
        self.assertIn('shell_cmds', folders)
        self.assertEqual(folders - self.directories, set())

    def test_lists_each_folder_a_package_build_reads(self):
        # target/ios-ports/<folder> in each port's build script, except the
        # build-*, ncurses-out-* and ncurses-gen folders the builds make.
        wanted = set()
        for script in (ROOT / 'ios/packages').glob('*/build.sh'):
            for folder in re.findall(r'ios-ports/([A-Za-z0-9._+-]+)', script.read_text()):
                # A comment's sentence may end right after the name.
                folder = folder.rstrip('.')
                if not folder.startswith(('build-', 'ncurses-out-', 'ncurses-gen')):
                    wanted.add(folder)
        self.assertIn('curl-8.11.1', wanted)
        self.assertEqual(wanted - self.directories, set())

    def test_every_package_in_the_build_list_has_a_build_script(self):
        script = (ROOT / 'ios/packages/build.sh').read_text()
        listed = re.findall(r'(?m)^([a-z0-9]+)\|[^|]+\|port\|', script)
        self.assertIn('vim', listed)
        for name in listed:
            self.assertTrue((ROOT / 'ios/packages' / name / 'build.sh').is_file(), name)


class Download(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.cache = Path(temp.name) / 'cache'
        self.data = b'archive bytes'
        self.calls = []

    def serve(self, data):
        def fake(url, path):
            self.calls.append(url)
            Path(path).write_bytes(data)
        return fake

    def test_downloads_into_the_cache_named_by_checksum(self):
        path = fetch.download('https://x.invalid/a', sha256(self.data), self.cache, self.serve(self.data))
        self.assertEqual(path, self.cache / sha256(self.data))
        self.assertEqual(path.read_bytes(), self.data)
        self.assertEqual(self.calls, ['https://x.invalid/a'])

    def test_a_cached_archive_is_not_downloaded_again(self):
        fetch.download('https://x.invalid/a', sha256(self.data), self.cache, self.serve(self.data))
        fetch.download('https://x.invalid/a', sha256(self.data), self.cache, self.serve(self.data))
        self.assertEqual(len(self.calls), 1)

    def test_a_corrupted_cache_entry_is_downloaded_again(self):
        self.cache.mkdir()
        (self.cache / sha256(self.data)).write_bytes(b'truncated')
        path = fetch.download('https://x.invalid/a', sha256(self.data), self.cache, self.serve(self.data))
        self.assertEqual(path.read_bytes(), self.data)
        self.assertEqual(len(self.calls), 1)

    def test_a_mismatched_download_fails_and_leaves_nothing_behind(self):
        with self.assertRaisesRegex(ValueError, f'SHA-256 is {sha256(b"evil")}, expected {SHA}'):
            fetch.download('https://x.invalid/a', SHA, self.cache, self.serve(b'evil'))
        self.assertEqual(list(self.cache.iterdir()), [])

    def test_a_failed_download_raises(self):
        def failing(url, path):
            raise fetch.subprocess.CalledProcessError(22, 'curl')
        with self.assertRaises(fetch.subprocess.CalledProcessError):
            fetch.download('https://x.invalid/a', SHA, self.cache, failing)
        self.assertFalse((self.cache / SHA).exists())

    def test_curl_is_limited_to_https_redirects_included(self):
        with mock.patch.object(fetch.subprocess, 'run') as run:
            fetch.curl('https://x.invalid/a', Path('/tmp/out'))
        command = run.call_args.args[0]
        self.assertEqual(command[0], 'curl')
        self.assertIn('-f', command[1])
        self.assertEqual(command[command.index('--proto') + 1], '=https')
        self.assertEqual(command[command.index('--proto-redir') + 1], '=https')
        self.assertEqual(command[-1], 'https://x.invalid/a')
        self.assertTrue(run.call_args.kwargs['check'])


class Unpack(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.out = self.root / 'ports'

    def write(self, data):
        path = self.root / sha256(data)
        path.write_bytes(data)
        return path, sha256(data)

    def test_the_top_folder_becomes_the_listed_name_with_a_stamp(self):
        path, digest = self.write(archive({'tool-1.0/src/main.c': b'int main;', 'tool-1.0/LICENSE': b'MIT'}))
        self.assertTrue(fetch.unpack(path, digest, self.out, 'tool'))
        self.assertEqual((self.out / 'tool/src/main.c').read_bytes(), b'int main;')
        self.assertEqual((self.out / 'tool' / fetch.STAMP).read_text(), digest + '\n')
        self.assertEqual(sorted(p.name for p in self.out.iterdir()), ['tool'])

    def test_xz_and_bzip2_archives_unpack_too(self):
        for compression in ['xz', 'bz2']:
            with self.subTest(compression=compression):
                path, digest = self.write(archive({'t/a.c': compression.encode()}, compression))
                fetch.unpack(path, digest, self.out, f'tool-{compression}')
                self.assertEqual((self.out / f'tool-{compression}/a.c').read_bytes(), compression.encode())

    def test_the_same_archive_is_not_unpacked_twice(self):
        path, digest = self.write(archive({'t/a.c': b'1'}))
        fetch.unpack(path, digest, self.out, 'tool')
        (self.out / 'tool/a.c').write_bytes(b'built output kept')
        self.assertFalse(fetch.unpack(path, digest, self.out, 'tool'))
        self.assertEqual((self.out / 'tool/a.c').read_bytes(), b'built output kept')

    def test_a_new_pin_replaces_the_folder_it_unpacked_before(self):
        old, old_digest = self.write(archive({'t/old.c': b'1'}))
        new, new_digest = self.write(archive({'t/new.c': b'2'}))
        fetch.unpack(old, old_digest, self.out, 'tool')
        self.assertTrue(fetch.unpack(new, new_digest, self.out, 'tool'))
        self.assertEqual(sorted(p.name for p in (self.out / 'tool').iterdir()), [fetch.STAMP, 'new.c'])

    def test_a_folder_it_did_not_unpack_is_kept(self):
        # Someone's own clone, being worked on, is never deleted.
        (self.out / 'tool').mkdir(parents=True)
        (self.out / 'tool/mine.c').write_bytes(b'work in progress')
        path, digest = self.write(archive({'t/a.c': b'1'}))
        with mock.patch('sys.stderr', new_callable=io.StringIO) as stderr:
            self.assertFalse(fetch.unpack(path, digest, self.out, 'tool'))
        self.assertIn('kept', stderr.getvalue())
        self.assertEqual(sorted(p.name for p in (self.out / 'tool').iterdir()), ['mine.c'])

    def test_an_archive_with_two_top_level_entries_is_refused(self):
        path, digest = self.write(archive({'a/x.c': b'1', 'b/y.c': b'2'}))
        with self.assertRaisesRegex(ValueError, 'exactly one folder'):
            fetch.unpack(path, digest, self.out, 'tool')
        self.assertFalse((self.out / 'tool').exists())

    def test_an_archive_of_a_single_file_is_refused(self):
        path, digest = self.write(archive({'README': b'1'}))
        with self.assertRaisesRegex(ValueError, 'exactly one folder'):
            fetch.unpack(path, digest, self.out, 'tool')

    def test_a_member_climbing_out_of_the_folder_is_refused(self):
        path, digest = self.write(archive({'t/a.c': b'1', '../escape.c': b'evil'}))
        with self.assertRaises(tarfile.FilterError):
            fetch.unpack(path, digest, self.out, 'tool')
        self.assertFalse((self.root / 'escape.c').exists())
        self.assertFalse((self.out / 'tool').exists())

    def test_an_absolute_member_stays_inside_and_is_then_refused(self):
        # The data filter strips the leading slash; the extra top-level
        # folder it leaves is refused, so nothing lands in /etc or the ports.
        path, digest = self.write(archive({'t/a.c': b'1', '/etc/escape.c': b'evil'}))
        with self.assertRaisesRegex(ValueError, 'exactly one folder'):
            fetch.unpack(path, digest, self.out, 'tool')
        self.assertEqual(list(self.out.iterdir()), [])

    def test_links_pointing_out_of_the_folder_are_refused(self):
        link = tarfile.TarInfo('t/passwd')
        link.type = tarfile.SYMTYPE
        link.linkname = '/etc/passwd'
        path, digest = self.write(archive({'t/a.c': b'1', 't/passwd': link}))
        with self.assertRaises(tarfile.FilterError):
            fetch.unpack(path, digest, self.out, 'tool')

    def test_device_files_are_refused(self):
        device = tarfile.TarInfo('t/null')
        device.type = tarfile.CHRTYPE
        path, digest = self.write(archive({'t/a.c': b'1', 't/null': device}))
        with self.assertRaises(tarfile.FilterError):
            fetch.unpack(path, digest, self.out, 'tool')

    def test_the_data_filter_is_asked_for_whatever_pythons_default(self):
        # Python 3.14 made it the default; the runners' older Pythons did not.
        path, digest = self.write(archive({'t/a.c': b'1'}))
        real = tarfile.TarFile.extractall
        with mock.patch.object(tarfile.TarFile, 'extractall', autospec=True, side_effect=real) as extract:
            fetch.unpack(path, digest, self.out, 'tool')
        self.assertEqual(extract.call_args.kwargs.get('filter'), 'data')

    def test_setuid_bits_are_dropped(self):
        info = tarfile.TarInfo('t/tool')
        info.mode = 0o4755
        buffer = io.BytesIO()
        with tarfile.open(fileobj=buffer, mode='w:gz') as tar:
            tar.addfile(info, io.BytesIO(b''))
        path, digest = self.write(buffer.getvalue())
        fetch.unpack(path, digest, self.out, 'tool')
        self.assertEqual((self.out / 'tool/tool').stat().st_mode & 0o7000, 0)


class FetchAll(unittest.TestCase):
    def test_fetches_each_source_and_reports_what_it_unpacked(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            first, second = archive({'a-1/a.c': b'a'}), archive({'b-2/b.c': b'b'})
            served = {'https://x.invalid/a': first, 'https://x.invalid/b': second}
            sources = [('a', sha256(first), 'https://x.invalid/a'), ('b', sha256(second), 'https://x.invalid/b')]

            def serve(url, path):
                Path(path).write_bytes(served[url])
            self.assertEqual(fetch.fetch_all(sources, root / 'cache', root / 'out', serve), ['a', 'b'])
            self.assertEqual(fetch.fetch_all(sources, root / 'cache', root / 'out', serve), [])
            self.assertEqual((root / 'out/b/b.c').read_bytes(), b'b')

    def test_stops_at_the_first_bad_checksum(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            sources = [('a', SHA, 'https://x.invalid/a'), ('b', SHA, 'https://x.invalid/b')]
            urls = []

            def serve(url, path):
                urls.append(url)
                Path(path).write_bytes(b'not it')
            with self.assertRaises(ValueError):
                fetch.fetch_all(sources, root / 'cache', root / 'out', serve)
            self.assertEqual(urls, ['https://x.invalid/a'])
            self.assertFalse((root / 'out').exists())


if __name__ == '__main__':
    unittest.main()
