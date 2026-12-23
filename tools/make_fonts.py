"""Собирает шрифты приложения crates/app/assets/fonts/*.ttf из исходных файлов tools/fonts.

Исходные шрифты: Inter для текста и Geologica для заголовков и крупных чисел (оба под
SIL Open Font License). Меняется три вещи:

  цифры одной ширины по умолчанию: в таблицах числа стоят ровными столбцами, а включать
  возможность шрифта `tnum` библиотека окна не умеет;

  начертание по умолчанию: у Geologica это было самое тонкое (100), и заголовки без явной
  насыщенности выходили волосяными; у Golos Text обычное начертание чуть плотнее, чтобы
  светлый текст на тёмном фоне не выглядел тонким;

  набор знаков: остаются латиница, кириллица, греческий и знаки, которые нужны интерфейсу.
  Остальные письменности берутся из шрифтов системы.

Запуск: python tools/make_fonts.py (нужен пакет fonttools).
"""
import io
import os

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

ROOT = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(ROOT, "fonts")
OUT = os.path.join(ROOT, "..", "crates", "app", "assets", "fonts")

# Файл -> оси: одно число закрепляет ось, тройка это наименьшее, обычное и наибольшее значение.
FONTS = {
    "Inter.ttf": {"wght": (400, 430, 900), "opsz": 14},
    "Geologica.ttf": {"wght": (300, 500, 900), "CRSV": 0, "SHRP": 0, "slnt": 0},
}


# Латиница, диакритика, греческий, кириллица, пунктуация, валюты, стрелки, математика, фигуры.
RANGES = [(0x20, 0x24F), (0x300, 0x36F), (0x370, 0x3FF), (0x400, 0x52F), (0x2000, 0x206F), (0x20A0, 0x20BF),
          (0x2100, 0x214F), (0x2190, 0x21FF), (0x2200, 0x22FF), (0x25A0, 0x25FF)]


def tabular(font):
    """Ставит вместо обычных цифр и знаков их варианты одной ширины из возможности `tnum`."""
    gsub = font["GSUB"].table
    lookups = set()
    for record in gsub.FeatureList.FeatureRecord:
        if record.FeatureTag == "tnum":
            lookups.update(record.Feature.LookupListIndex)
    mapping = {}
    for index in lookups:
        for sub in gsub.LookupList.Lookup[index].SubTable:
            sub = getattr(sub, "ExtSubTable", sub)
            mapping.update(getattr(sub, "mapping", {}))
    changed = 0
    for table in font["cmap"].tables:
        for code, name in list(table.cmap.items()):
            if name in mapping:
                table.cmap[code] = mapping[name]
                changed += 1
    return len(mapping), changed


for name, axes in FONTS.items():
    font = TTFont(os.path.join(SRC, name))
    font = instancer.instantiateVariableFont(font, axes)
    found, changed = tabular(font)
    # Урезание набора знаков работает только с заново прочитанным шрифтом.
    buffer = io.BytesIO()
    font.save(buffer)
    buffer.seek(0)
    font = TTFont(buffer)
    options = subset.Options()
    options.layout_features = ["*"]
    options.name_IDs = ["*"]
    options.notdef_outline = True
    keep = subset.Subsetter(options)
    keep.populate(unicodes=[c for a, b in RANGES for c in range(a, b + 1)])
    keep.subset(font)
    font.save(os.path.join(OUT, name))
    check = TTFont(os.path.join(OUT, name))
    cmap, hmtx = check.getBestCmap(), check["hmtx"]
    widths = {hmtx[cmap[ord(c)]][0] for c in "0123456789"}
    weight = [(a.axisTag, a.minValue, a.defaultValue, a.maxValue) for a in check["fvar"].axes]
    print(f"{name}: знаков одной ширины {found}, ширины цифр {sorted(widths)}, оси {weight}, {os.path.getsize(os.path.join(OUT, name)) // 1024} КБ")
    # У Geologica между начертаниями цифры расходятся на две тысячных кегля: глазом это не видно.
    assert max(widths) - min(widths) <= check["head"].unitsPerEm * 0.005, "цифры должны быть одной ширины"
