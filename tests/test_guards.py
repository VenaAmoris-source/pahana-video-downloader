import socket
import unittest
from unittest.mock import patch

from app.extract import Variant, locate
from app.network import CDNS, PAGES, Problem, Web, checked, public_ips, share_url


class Guards(unittest.TestCase):
    def test_url_policy(self):
        for address in ("file:///tmp/video", "http://douyin.com/", "https://127.0.0.1/",
                        "https://www.tiktok.com:80/", "https://tiktok.com.example.org/",
                        "https://user@www.douyin.com/", "https://www.tiktok.com\\@evil.invalid/"):
            with self.subTest(address=address), self.assertRaises(Problem):
                checked(address, CDNS)

    def test_dns_requires_every_address_to_be_public(self):
        records = [(socket.AF_INET,socket.SOCK_STREAM,6,"",(ip,443))
                   for ip in ("8.8.8.8","127.0.0.1")]
        with patch("socket.getaddrinfo",return_value=records), self.assertRaises(Problem):
            public_ips("www.tiktok.com")

    def test_redirect_checked_before_connect(self):
        from unittest.mock import MagicMock
        response = MagicMock(status=302)
        from urllib3._collections import HTTPHeaderDict
        response.headers = HTTPHeaderDict({"Location":"https://localhost/"})
        with patch("app.network.public_ips", return_value=["8.8.8.8"]) as resolve, \
             patch("app.network.urllib3.HTTPSConnectionPool") as factory:
            factory.return_value.urlopen.return_value = response
            with self.assertRaises(Problem):
                Web().fetch("https://vm.tiktok.com/example/", roots=PAGES)
            resolve.assert_called_once_with("vm.tiktok.com")
            self.assertEqual(factory.call_args.args[0], "8.8.8.8")

    def test_post_routes_and_shared_text(self):
        post = locate(Web(),"分享 https://example.org/ https://www.douyin.com/?modal_id=7604779420431320485。")
        self.assertEqual(post.id,"7604779420431320485")
        with self.assertRaises(Problem):
            locate(Web(),"https://www.tiktok.com/@profile")
        self.assertEqual(share_url("A https://www.tiktok.com/t/slug/… B"),"https://www.tiktok.com/t/slug/")

    def test_best_order(self):
        clean = Variant([],720,1280,1000,30,"hevc",10600,"clean")
        higher = Variant([],1080,1920,1500,30,"h264",11000,"marked")
        small = Variant([],576,1024,1200,60,"h264",11500,"clean")
        self.assertEqual(sorted([higher,small,clean],key=Variant.rank,reverse=True),[clean,small,higher])


if __name__ == "__main__":
    unittest.main()
