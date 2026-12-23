"""Собирает словари игровых текстов crates/app/assets/gamedata/<код>.json.gz.

Источник: RePoE (https://repoe-fork.github.io/poe2), общедоступная выгрузка данных игры
на всех её языках. Тексты принадлежат Grinding Gear Games.

В словаре три части:
  stats  шаблоны свойств: английский текст без чисел -> «порядок чисел|перевод с {0}, {1}»
  names  названия: английское -> перевод (базы вещей, камни, классы, узлы дерева)
  nodes  названия узлов дерева по номеру узла

Скачанные файлы кладутся в target/repoe и повторно не качаются."""
import gzip, json, os, re, sys, urllib.parse, urllib.request

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
CACHE = os.path.join(ROOT, "target", "repoe")
OUT = os.path.join(ROOT, "crates", "app", "assets", "gamedata")
BASE = "https://repoe-fork.github.io/poe2"
LANGS = {"ru": "Russian", "fr": "French", "de": "German", "es": "Spanish", "pt": "Portuguese",
         "ja": "Japanese", "ko": "Korean", "th": "Thai", "zh-tw": "Traditional Chinese"}
STAT_FILES = ["stat_descriptions", "passive_skill_stat_descriptions", "advanced_mod_stat_descriptions"]
FILES = ["stat_translations/" + f for f in STAT_FILES] + ["base_items", "skill_gems", "characters", "ascendancies", "passive_skill_trees/Default"]


def load(folder, name):
    path = os.path.join(CACHE, (folder or "English").replace(" ", "_") + "_" + name.replace("/", "_") + ".json")
    if not os.path.exists(path):
        url = BASE + "/" + (urllib.parse.quote(folder) + "/" if folder else "") + name + ".min.json"
        req = urllib.request.Request(url, headers={"User-Agent": "exile-lens-data-tool"})
        with urllib.request.urlopen(req, timeout=180) as r, open(path, "wb") as f:
            f.write(r.read())
    with open(path, encoding="utf8") as f:
        return json.load(f)


def plain(text):
    """[Метка|текст] -> текст, [Текст] -> Текст."""
    return re.sub(r"\[([^\]|]*)\|([^\]]*)\]", r"\2", re.sub(r"\[([^\]|]*)\]", r"\1", text))


def scan(text, marks=None):
    """Заменяет числа на #. Возвращает (текст без чисел, список чисел как они написаны).

    Тот же разбор повторён на Rust в crates/app/src/gamedata.rs, они обязаны совпадать.
    Число: цифры с необязательной дробной частью, либо диапазон (1-2). Знак + или - входит
    в число, если стоит в начале текста или после пробела. `marks` это символы-заглушки,
    которые считаются числами: так размечаются подстановки шаблона."""
    out, tokens, i, n = [], [], 0, len(text)
    digit = lambda c: c.isascii() and c.isdigit()

    def number(j):
        k = j
        while k < n and digit(text[k]):
            k += 1
        if k < n - 1 and text[k] == "." and digit(text[k + 1]):
            k += 1
            while k < n and digit(text[k]):
                k += 1
        return k

    def value(j):
        """Конец числа, диапазона или заглушки, начиная с j. Если там не число, возвращает j."""
        if j >= n:
            return j
        if marks and text[j] in marks:
            return j + 1
        if digit(text[j]):
            return number(j)
        if text[j] == "(" and j + 1 < n and digit(text[j + 1]):
            a = number(j + 1)
            if a < n and text[a] == "-" and a + 1 < n and digit(text[a + 1]):
                b = number(a + 1)
                if b < n and text[b] == ")":
                    return b + 1
        return j

    while i < n:
        c = text[i]
        start = i
        if c in "+-" and (i == 0 or text[i - 1] == " "):
            start = i + 1
        end = value(start)
        if end > start:
            tokens.append(text[i:end])
            out.append("#")
            i = end
        else:
            out.append(c)
            i += 1
    return " ".join("".join(out).lower().split()), tokens


def render(entry, mark):
    """Строка шаблона с подстановками в виде, в каком её покажет игра. `mark(i)` даёт заглушку для {i}."""
    text = plain(entry["string"])
    formats = entry.get("format", [])

    def sub(m):
        i = int(m.group(1))
        f = formats[i] if i < len(formats) else "#"
        return f.replace("#", mark(i)) if "#" in f else mark(i)

    return re.sub(r"\{(\d+)(?::[^}]*)?\}", sub, text)


def stats_dictionary(folder, lang_key):
    out = {}
    for name in STAT_FILES:
        english = load(None, "stat_translations/" + name)
        local = load(folder, "stat_translations/" + name)
        by_ids = {tuple(e["ids"]): e for e in local}
        for e in english:
            other = by_ids.get(tuple(e["ids"]))
            if not other or len(e["English"]) != len(other.get(lang_key, [])):
                continue
            for en, lo in zip(e["English"], other[lang_key]):
                # Заглушки: символы из личной области Юникода, по одному на номер подстановки.
                marks = {chr(0xE000 + i): i for i in range(10)}
                en_lines = render(en, lambda i: chr(0xE000 + i)).split("\n")
                lo_lines = render(lo, lambda i: "{%d}" % i).split("\n")
                if len(en_lines) != len(lo_lines):
                    continue
                for en_line, lo_line in zip(en_lines, lo_lines):
                    key, tokens = scan(en_line.strip(), marks)
                    if not key or key in out:
                        continue
                    # Знак, вставленный форматом перед числом, приходит вместе с числом из английской строки.
                    lo_line = re.sub(r"(^|\s)[+](\{\d\})", r"\1\2", lo_line.strip())
                    slots = "".join(str(marks[t[-1]]) if t[-1] in marks else "L" for t in tokens)
                    out[key] = slots + "|" + lo_line
    return out


def names_dictionary(folder):
    names, nodes = {}, {}

    def pair(en, lo):
        # В названиях встречается та же разметка, что и в свойствах: [Jewel|самоцвета].
        lo = plain(lo) if lo else lo
        if en and lo and en != lo:
            names.setdefault(en, lo)

    en_items, lo_items = load(None, "base_items"), load(folder, "base_items")
    for key, item in en_items.items():
        if key in lo_items and item.get("domain") in ("item", "flask", "misc", "undefined") and "Currency" not in key:
            pair(item.get("name"), lo_items[key].get("name"))
    en_gems, lo_gems = load(None, "skill_gems"), load(folder, "skill_gems")
    for key, gem in en_gems.items():
        if key in lo_gems:
            pair(gem.get("base_item", {}).get("display_name"), lo_gems[key].get("base_item", {}).get("display_name"))
    for en, lo in zip(load(None, "characters"), load(folder, "characters")):
        pair(en.get("name"), lo.get("name"))
    en_asc, lo_asc = load(None, "ascendancies"), load(folder, "ascendancies")
    for key, asc in en_asc.items():
        if key in lo_asc:
            pair(asc.get("name"), lo_asc[key].get("name"))
    en_tree, lo_tree = load(None, "passive_skill_trees/Default")["passives"], load(folder, "passive_skill_trees/Default")["passives"]
    for key, node in en_tree.items():
        lo = lo_tree.get(key, {}).get("name")
        if lo and node.get("name"):
            nodes[str(node["hash"])] = plain(lo)
            pair(node["name"], lo)
    return names, nodes


def art_paths():
    """Где лежат картинки: английское название вещи или камня -> путь без расширения."""
    items, gems = {}, {}
    for key, item in load(None, "base_items").items():
        path = (item.get("visual_identity") or {}).get("dds_file")
        if path and item.get("name") and "Currency" not in key:
            items.setdefault(item["name"], path[:-4] if path.endswith(".dds") else path)
    for gem in load(None, "skill_gems").values():
        name, path = gem.get("base_item", {}).get("display_name"), gem.get("icon_dds_file")
        if name and path:
            path = path.replace("/4k/", "/")
            gems.setdefault(name, path[:-4] if path.endswith(".dds") else path)
    # У уникальных вещей своя картинка, отличная от картинки базы.
    uniques = {}
    for unique in load(None, "uniques").values():
        path = (unique.get("visual_identity") or {}).get("dds_file")
        if path and unique.get("name") and not unique.get("is_alternate_art"):
            uniques.setdefault(unique["name"], path[:-4] if path.endswith(".dds") else path)
    return {"items": items, "gems": gems, "uniques": uniques}


def main():
    os.makedirs(CACHE, exist_ok=True)
    os.makedirs(OUT, exist_ok=True)
    art = art_paths()
    art_file = os.path.join(OUT, "..", "art.json.gz")
    with open(art_file, "wb") as f:
        f.write(gzip.compress(json.dumps(art, ensure_ascii=False, separators=(",", ":"), sort_keys=True).encode("utf8"), 9, mtime=0))
    print(f"картинки: вещей {len(art['items'])}, камней {len(art['gems'])}, файл {os.path.getsize(art_file) // 1024} КБ")
    wanted = [a for a in sys.argv[1:] if a != "art"] or ([] if "art" in sys.argv[1:] else list(LANGS))
    for code in wanted:
        folder = LANGS[code]
        stats = stats_dictionary(folder, folder)
        names, nodes = names_dictionary(folder)
        data = json.dumps({"stats": stats, "names": names, "nodes": nodes}, ensure_ascii=False, separators=(",", ":"), sort_keys=True)
        path = os.path.join(OUT, code + ".json.gz")
        with open(path, "wb") as f:
            f.write(gzip.compress(data.encode("utf8"), 9, mtime=0))
        print(f"{code}: свойств {len(stats)}, названий {len(names)}, узлов {len(nodes)}, файл {os.path.getsize(path) // 1024} КБ")


if __name__ == "__main__":
    main()
