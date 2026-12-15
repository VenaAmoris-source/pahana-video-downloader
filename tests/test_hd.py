import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from app.extract import Post, Variant
from app.media import BelowMinimum, Product, make_video, prepare
from app.network import Problem


class MinimumResolution(unittest.TestCase):
    def test_selection_is_based_on_measured_short_edge(self):
        sizes = [(720, 1280), (1920, 1080), (2160, 3840)]
        post = Post("TikTok", "1", "", None, formats=[
            Variant([], 2160, 3840, watermark="clean"), Variant([], 720, 1280), Variant([])])

        def measure(post, variant, folder, index, minimum):
            w, h = sizes[index]
            if min(w, h) < minimum:
                raise BelowMinimum(dict(width=w, height=h))
            path = folder / "TikTok-1.mp4"
            path.write_bytes(bytes([index]))
            return Product(path, "video/mp4", dict(width=w, height=h, watermark=variant.watermark,
                                                   bitrate_kbps=500, fps=30))

        with tempfile.TemporaryDirectory() as directory, patch("app.media.make_video", side_effect=measure):
            folder = Path(directory)
            result = prepare(post, "1080plus", None, folder)
            self.assertEqual(result.path.read_bytes(), bytes([2]))
            self.assertEqual(list(folder.iterdir()), [result.path])

    def test_low_source_rejected_before_conversion(self):
        for w,h in ((720,1280),(1920,800),(1079,1920)):
            with self.subTest(size=(w,h)), tempfile.TemporaryDirectory() as directory, \
                 patch("app.media.download_urls"), \
                 patch("app.media.inspect_video", return_value=({},dict(width=w,height=h),{})), \
                 patch("app.media.command") as ffmpeg:
                with self.assertRaises(BelowMinimum):
                    make_video(None, Variant([]), Path(directory), 0, 1080)
                ffmpeg.assert_not_called()

    def test_entirely_unreachable_sources_keep_the_operational_error(self):
        post = Post("Douyin", "1", "", None, formats=[Variant([])])
        with tempfile.TemporaryDirectory() as directory, \
             patch("app.media.make_video", side_effect=Problem("CDN unavailable", 502)):
            with self.assertRaises(Problem) as caught:
                prepare(post, "1080plus", None, Path(directory))
            self.assertEqual(caught.exception.status, 502)
