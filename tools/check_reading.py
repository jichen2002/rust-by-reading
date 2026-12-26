"""检查 GitHub 导读中的双向引用，以及 mdbook build 生成的离线链接。"""

import argparse
import re
from collections import Counter
from html.parser import HTMLParser
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BOOK = ROOT / "target/book"


def require(condition, message):
    if not condition:
        raise SystemExit(f"导航检查失败，{message}")


class Markdown:
    """只解析仓库使用的显式锚点、引用式链接和单行定义，略过代码块。"""

    def __init__(self, path):
        self.path = path
        self.sections = {}
        self.definitions = {}
        self.refs = []
        seen = set()
        section = None
        fenced = False
        for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            if line.lstrip().startswith(("```", "~~~")):
                fenced = not fenced
                continue
            if fenced:
                continue
            where = f"{path.relative_to(ROOT)}:{number}"
            require(not re.search(r"\]\([^)]*(?:GUIDE|READING)\.md(?:[#?)]|$)", line, re.I),
                    f"{where} 导读或索引请使用引用式链接，以便书稿替换为本地章节")
            # 同一行的第一个 id 给 GitHub 用，若有第二个则供连续阅读和打印定位。
            anchors = re.findall(r'<a id="([^"]+)"></a>', line)
            if anchors:
                for anchor in anchors:
                    require(anchor not in seen, f"{where} 重复锚点 #{anchor}")
                    seen.add(anchor)
                require(len(anchors) <= 2, f"{where} 同一行只放小节锚点和可选的打印别名")
                section = anchors[0]
                self.sections[section] = anchors[-1]
            definition = re.fullmatch(r"\[([\w-]+)\]:\s*(\S+)\s*", line)
            if definition:
                key, url = definition.groups()
                require(key not in self.definitions, f"{where} 重复定义 [{key}]")
                self.definitions[key] = url
            for key in re.findall(r"\]\[([\w-]+)\]", line):
                self.refs.append((section, key, where))


def check_entry_points(pages, routes):
    """目录和各篇 README 使用普通链接，也要能直接打开对应的显式锚点。"""
    by_path = {page.path: page for page in pages.values()}
    readmes = set()
    paths = [ROOT / "README.md", *ROOT.glob("projects/*/README.md")]
    for path in paths:
        for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            for filename, anchor in re.findall(r"\]\(([^()# ]*(?:GUIDE|READING)\.md)#([\w-]+)\)", line):
                page = by_path.get((path.parent / filename).resolve())
                require(page and anchor in page.sections,
                        f"{path.relative_to(ROOT)}:{number} 无效入口 {filename}#{anchor}")
                if page is pages["reading"] and path.parent != ROOT:
                    readmes.add((anchor, path.parent.name))
    require(readmes == routes, f"项目 README 和导读所列路线不一致，差异为 {sorted(readmes ^ routes)}")


def check_source():
    pages = {"reading": Markdown(ROOT / "READING.md")}
    for path in sorted(ROOT.glob("projects/[0-9][0-9]-*/GUIDE.md")):
        pages[path.parent.name] = Markdown(path)
    links = Markdown(ROOT / "book/links.md").definitions
    targets = {}
    for chapter, page in pages.items():
        for section in page.sections:
            key = section if chapter == "reading" else f"p{chapter[:2]}-{section}"
            require(key not in targets, f"多个章节共用引用名 [{key}]")
            targets[key] = chapter, section

    index = pages["reading"]
    indexed = {key for _, key, _ in index.refs}
    sections = {key for key in targets if key.startswith("p")}
    require(sections <= indexed, f"索引漏掉了 {sorted(sections - indexed)}")
    menu = re.findall(r"\]\(#([\w-]+)\)", index.path.read_text(encoding="utf-8"))
    require(set(menu) == set(index.sections), "索引内的目录与主题锚点不一致")
    require(set(links) == set(targets), f"书稿与源文档的锚点清单不一致，差异为 {sorted(set(links) ^ set(targets))}")

    edges = {}
    routes = set()
    backlinks = set()
    expected = {chapter: Counter() for chapter in pages}
    for chapter, page in pages.items():
        for section, key, where in page.refs:
            require(key in targets, f"{where} 找不到 [{key}] 对应的讲解")
            dest, anchor = targets[key]
            target = pages[dest]
            url = page.definitions.get(key, "")
            filename, _, fragment = url.partition("#")
            path = (page.path.parent / filename).resolve() if filename else page.path
            require(path == target.path and fragment == anchor,
                    f"{where} [{key}] 应指向 {target.path.relative_to(ROOT)}#{anchor}，实际为 {url or '未定义'}")
            local = f"{dest}.md#{target.sections[anchor]}"
            require(links.get(key) == local, f"book/links.md 中 [{key}] 应指向 {local}")
            expected[chapter][local.replace(".md#", ".html#")] += 1
            if dest == chapter:
                continue
            if chapter == "reading":
                if section and section.startswith("r-"):
                    routes.add((section, dest))
            elif dest == "reading":
                backlinks.add((key, chapter))
            else:
                require(section, f"{where} 跨篇引用 [{key}] 前缺少本节锚点")
                edges[f"p{chapter[:2]}-{section}", key] = where

    for (start, end), where in edges.items():
        require((end, start) in edges, f"{where} 从 [{start}] 到 [{end}] 缺少对应小节的回链")
    for route, chapter in sorted(routes):
        require((route, chapter) in backlinks, f"{chapter} 缺少返回阅读路径 [{route}] 的链接")
    for chapter in sorted(pages.keys() - {"reading"}):
        require(("lookup", chapter) in backlinks, f"{chapter} 缺少返回 [lookup] 的链接")
        require(any(dest == chapter for _, dest in routes), f"主题路径没有覆盖 {chapter}")
    require({k for k, _ in routes} == set(menu) - {"lookup"}, "存在没有关联项目的路线")
    require(routes == {(k, name) for k, name in backlinks if k != "lookup"}, "导读列出了不经过本篇的路线")
    for chapter, page in pages.items():
        unused = page.definitions.keys() - {key for _, key, _ in page.refs}
        require(not unused, f"{chapter} 有未使用的链接定义 {sorted(unused)}")
    check_entry_points(pages, backlinks)
    print(f"已核对 {len(sections)} 个讲解锚点、{len(set(menu)) - 1} 条路线和各篇 README")
    print(f"已核对 {len(pages) - 1} 篇导读、{len(edges) // 2} 对跨篇引用、{len(routes)} 处路径回链")
    return expected


class Page(HTMLParser):
    def __init__(self, path):
        super().__init__()
        self.anchors = Counter()
        self.links = Counter()
        require(path.is_file(), f"缺少 {path.name}，请先运行 mdbook build")
        self.feed(path.read_text(encoding="utf-8"))
        self.close()

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if "id" in attrs:
            self.anchors[attrs["id"]] += 1
        if tag == "a" and "href" in attrs:
            self.links[attrs["href"]] += 1


def check_html(expected):
    pages = {f"{name}.html": Page(BOOK / f"{name}.html") for name in expected}
    # 打印页会把不同篇的目标放到同一份 HTML，章节内唯一还不够。
    printed = Page(BOOK / "print.html")
    fragments = Counter()
    for chapter, urls in expected.items():
        source = f"{chapter}.html"
        links = pages[source].links
        for url in links:
            require(not re.search(r"(?:GUIDE|READING)\.md(?:[?#]|$)", url, re.I),
                    f"{source} 仍跳到 Markdown，目标为 {url}")
        for url, count in urls.items():
            require(links[url] >= count, f"{source} 应有 {count} 个指向 {url} 的链接，实际为 {links[url]}")
            target, fragment = url.split("#")
            require(pages[target].anchors[fragment] == 1, f"{url} 的目标锚点缺失或重复")
            fragments[fragment] += count
    for fragment, count in fragments.items():
        require(printed.anchors[fragment] == 1, f"打印版中 #{fragment} 缺失或重名")
        require(printed.links[f"#{fragment}"] >= count, f"打印版中指向 #{fragment} 的链接未完整转换")
    print(f"已核对连续阅读版和打印版各 {sum(c.total() for c in expected.values())} 个导航链接")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source-only", action="store_true", help="只检查 Markdown，跳过构建产物")
    args = parser.parse_args()
    try:
        expected = check_source()
        if not args.source_only:
            check_html(expected)
    except OSError as error:
        raise SystemExit(f"无法读取导航文件，{error}") from error
