"""Собирает архив программы для раздачи.

    python tools/package.py <путь к собранной программе> <имя архива без расширения>

В архиве лежат программа и те части Path of Building 2, без которых она не считает:
исходники на Lua, данные игры, дерево умений и библиотеки Lua. Всё, что нужно только
самому Path of Building (его окно, выгрузка данных, картинки старых деревьев), не берётся.
Результат: dist/<имя>.zip.
"""
import os
import shutil
import sys
import zipfile

ROOT = os.path.normpath(os.path.join(os.path.dirname(__file__), ".."))
POB = "vendor/PathOfBuilding-PoE2"


def latest_tree(src):
    versions = sorted(
        (d for d in os.listdir(os.path.join(src, "TreeData")) if d[0].isdigit()),
        key=lambda v: [int(p) for p in v.split("_")],
    )
    return versions[-1]


def wanted(rel, latest):
    """Нужен ли программе файл из папки src Path of Building."""
    parts = rel.split("/")
    if parts[0] == "Export":
        return False
    if parts[0] == "TreeData" and len(parts) > 2:
        if rel.endswith(".lua"):
            return True
        # Картинки узлов нужны только для текущего дерева: старые билды открываются без них.
        return parts[1] == latest and rel.endswith(".zst")
    return not rel.endswith((".png", ".jpg", ".psd"))


def main():
    exe, name = sys.argv[1], sys.argv[2]
    out = os.path.join(ROOT, "dist", name)
    shutil.rmtree(out, ignore_errors=True)
    os.makedirs(out)
    shutil.copy2(exe, os.path.join(out, os.path.basename(exe)))
    shutil.copy2(os.path.join(ROOT, "LICENSE"), os.path.join(out, "LICENSE.txt"))

    pob = os.path.join(ROOT, POB)
    src = os.path.join(pob, "src")
    latest = latest_tree(src)
    count = 0
    for folder, _, files in os.walk(src):
        for file in files:
            path = os.path.join(folder, file)
            rel = os.path.relpath(path, src).replace("\\", "/")
            if wanted(rel, latest):
                to = os.path.join(out, POB, "src", rel)
                os.makedirs(os.path.dirname(to), exist_ok=True)
                shutil.copy2(path, to)
                count += 1
    shutil.copytree(os.path.join(pob, "runtime", "lua"), os.path.join(out, POB, "runtime", "lua"))
    shutil.copy2(os.path.join(pob, "LICENSE.md"), os.path.join(out, POB, "LICENSE.md"))

    archive = out + ".zip"
    if os.path.exists(archive):
        os.remove(archive)
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for folder, _, files in os.walk(out):
            for file in files:
                path = os.path.join(folder, file)
                z.write(path, os.path.join(name, os.path.relpath(path, out)))
    print(f"{count} Path of Building files, archive {os.path.getsize(archive) / 1e6:.1f} MB: {archive}")


if __name__ == "__main__":
    main()
