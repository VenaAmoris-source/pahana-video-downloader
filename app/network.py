"""Bounded HTTPS reads. Resolve and connect to the same validated address."""
import ipaddress
import re
import socket
import time
from contextlib import contextmanager
from http.cookiejar import CookieJar, DefaultCookiePolicy
from io import BytesIO
from urllib.parse import urljoin, urlsplit
from urllib.request import Request

import certifi
import urllib3

UA = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 Version/17.0 Mobile/15E148 Safari/604.1"
PAGES = ("tiktok.com", "douyin.com", "iesdouyin.com")
CDNS = PAGES + ("tiktokcdn.com", "tiktokcdn-us.com", "tiktokcdn-eu.com", "byteoversea.com",
                "ibytedtos.com", "musical.ly", "tiktokv.com", "tiktokv.us", "tiktokcdn-us.net",
                "douyinvod.com", "douyinpic.com", "byteimg.com", "pstatp.com", "amemv.com",
                "bytedance.com", "bytecdn.cn", "zjcdn.com", "snssdk.com", "tiktokcdn-eu.net")
PAGE_LIMIT = 10 * 1024**2


class Problem(Exception):
    def __init__(self, message, status=502):
        super().__init__(message)
        self.status = status


def belongs(host, roots):
    return any(host == root or host.endswith("." + root) for root in roots)


def checked(url, roots):
    try:
        p = urlsplit(url)
        if (len(url) <= 16384 and p.scheme == "https" and p.hostname and not p.username
                and "@" not in p.netloc and p.port in (443, None)
                and re.fullmatch(r"[a-zA-Z0-9.-]+(?::443)?", p.netloc)
                and belongs(p.hostname, roots) and not re.search(r"[\x00-\x20\\\x7f]", url)):
            return p
    except (TypeError, ValueError):
        pass
    raise Problem("Địa chỉ không thuộc miền HTTPS được hỗ trợ.", 422)


def share_url(text):
    for match in re.finditer(r"""https?://[^\s<>"'，。！？、【】（）]+""", text, re.I):
        url = match.group().rstrip(".,!?);:]}…")
        try:
            checked(url, PAGES)
        except Problem:
            continue
        return url
    raise Problem("Hãy dán liên kết HTTPS của một bài đăng Douyin hoặc TikTok.", 422)


def public_ips(host):
    records = socket.getaddrinfo(host, 443, type=socket.SOCK_STREAM)
    addresses = list(dict.fromkeys(r[4][0] for r in records))
    if not addresses or any(not ipaddress.ip_address(ip).is_global
                            or ipaddress.ip_address(ip).is_multicast
                            or getattr(ipaddress.ip_address(ip), "ipv4_mapped", None)
                            or getattr(ipaddress.ip_address(ip), "sixtofour", None)
                            or getattr(ipaddress.ip_address(ip), "teredo", None) for ip in addresses):
        raise Problem("Máy chủ nguồn không có địa chỉ Internet công cộng.")
    return sorted(addresses, key=lambda ip: ":" in ip)


class CookieResponse:
    def __init__(self, headers):
        self.headers = headers

    def info(self):
        return self.headers


class Web:
    def __init__(self):
        self.cookies = CookieJar(policy=DefaultCookiePolicy(
            strict_ns_domain=DefaultCookiePolicy.DomainStrictNonDomain))

    @contextmanager
    def open(self, url, roots=CDNS, referer=None, agent=UA):
        pool = response = None
        try:
            for _ in range(7):
                p = checked(url, roots)
                request = Request(url)
                self.cookies.add_cookie_header(request)
                headers = {"Host": p.hostname, "User-Agent": agent, "Accept": "*/*",
                           "Accept-Encoding": "identity", "Accept-Language": "en-US,en;q=0.9"}
                if referer:
                    headers["Referer"] = referer
                if cookie := request.get_header("Cookie"):
                    headers["Cookie"] = cookie
                ips = public_ips(p.hostname)
                for i, ip in enumerate(ips[:3]):
                    pool = urllib3.HTTPSConnectionPool(ip, port=443, server_hostname=p.hostname,
                        assert_hostname=p.hostname, ca_certs=certifi.where(), cert_reqs="CERT_REQUIRED")
                    try:
                        response = pool.urlopen("GET", p.path + ("?" + p.query if p.query else ""),
                            headers=headers, preload_content=False, redirect=False, retries=False,
                            timeout=urllib3.Timeout(connect=4, read=12))
                        break
                    except (urllib3.exceptions.HTTPError, OSError):
                        pool.close()
                        if i + 1 == min(3, len(ips)):
                            raise
                self.cookies.extract_cookies(CookieResponse(response.headers), request)
                if response.status in (301, 302, 303, 307, 308):
                    url = urljoin(url, response.headers.get("Location", ""))
                    response.close()
                    pool.close()
                    continue
                if response.status != 200:
                    raise Problem(f"Nguồn trả về HTTP {response.status}.")
                yield response, url
                return
            raise Problem("Nguồn chuyển hướng quá nhiều lần.")
        except (OSError, urllib3.exceptions.HTTPError, ValueError) as exc:
            raise Problem("Không thể kết nối tới nguồn media.") from exc
        finally:
            if response is not None:
                response.close()
            if pool is not None:
                pool.close()

    def fetch(self, url, *, roots=CDNS, target=None, limit=PAGE_LIMIT, referer=None, agent=UA):
        output = target if target is not None else BytesIO()
        with self.open(url, roots, referer, agent) as (response, final):
            length = response.headers.get("Content-Length")
            if length and int(length) > limit:
                raise Problem("File vượt giới hạn dung lượng.", 413)
            if response.headers.get("Content-Encoding", "identity").lower() != "identity":
                raise Problem("Nguồn dùng mã hóa truyền tải không được hỗ trợ.")
            size = 0
            deadline = time.monotonic() + (120 if target else 25)
            for chunk in response.stream(128 * 1024, decode_content=False):
                size += len(chunk)
                if size > limit:
                    raise Problem("File vượt giới hạn dung lượng.", 413)
                if time.monotonic() > deadline:
                    raise Problem("Nguồn phản hồi quá chậm.", 504)
                output.write(chunk)
            if not size or (length and size != int(length)):
                raise Problem("Nguồn trả về file chưa hoàn chỉnh.")
            return (size if target else output.getvalue()), final, dict(response.headers)
