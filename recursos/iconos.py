#!/usr/bin/env python3
"""Genera assets/Iconos.ttf con los iconos de irishot, dibujados aquí en SVG sobre una rejilla de 24.

Hace falta Inkscape (pasa los trazos a contornos y los une) y fontTools (arma la fuente).
Uso, desde la raíz del repo: python3 recursos/iconos.py
"""

import subprocess
import tempfile
import xml.etree.ElementTree as ET
from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.cu2quPen import Cu2QuPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.svgLib.path import parse_path

DESTINO = Path(__file__).resolve().parent.parent / "assets" / "Iconos.ttf"
# Unidades de la fuente por cada una de la rejilla: así el glifo mide de alto y de ancho lo que la letra que se pida.
ESCALA = 100
EM = 24 * ESCALA

RELLENO = 'fill="currentColor" stroke="none"'
CALADO = 'fill-rule="evenodd" ' + RELLENO


def trazo(d, extra=""):
    return f'<path d="{d}" {extra}/>'


def circulo(x, y, r):
    return f"M{x - r} {y}a{r} {r} 0 1 0 {2 * r} 0a{r} {r} 0 1 0 {-2 * r} 0Z"


def caja(x, y, ancho, alto, r):
    w, h = ancho - 2 * r, alto - 2 * r
    return (
        f"M{x + r} {y}h{w}a{r} {r} 0 0 1 {r} {r}v{h}a{r} {r} 0 0 1 {-r} {r}"
        f"h{-w}a{r} {r} 0 0 1 {-r} {-r}v{-h}a{r} {r} 0 0 1 {r} {-r}Z"
    )


def puntos():
    sitios = (5, 9.7, 14.3, 19)
    radios = ((1.1, 1.6, 1.6, 1.1), (1.6, 2.3, 2.3, 1.6), (1.6, 2.3, 2.3, 1.6), (1.1, 1.6, 1.6, 1.1))
    return trazo("".join(circulo(x, y, radios[j][i]) for j, y in enumerate(sitios) for i, x in enumerate(sitios)), RELLENO)


# En el orden de sus códigos, a partir de U+E000 (los que se usan en menu.rs y editor.rs).
ICONOS = {
    "captura": trazo(
        "M8.3 4.3A2 2 0 0 1 10 3.4h4a2 2 0 0 1 1.7.9L16.8 6H18a3 3 0 0 1 3 3v8a3.5 3.5 0 0 1-3.5 3.5h-11"
        "A3.5 3.5 0 0 1 3 17V9a3 3 0 0 1 3-3h1.2Z" + circulo(12, 12.8, 3.6),
        CALADO,
    ),
    "video": trazo(caja(2.5, 5.5, 13.5, 13, 3.8), RELLENO)
    + trazo("M17.3 10.4l3.2-2.1c.7-.4 1.5 0 1.5.9v5.6c0 .9-.8 1.3-1.5.9l-3.2-2.1Z", RELLENO),
    "texto": trazo(
        caja(3, 3, 18, 18, 5) + caja(7, 7.6, 10, 2, 1) + caja(7, 11, 10, 2, 1) + caja(7, 14.4, 6.5, 2, 1), CALADO
    ),
    "qr": trazo(
        "".join(
            caja(*c)
            for c in (
                (3, 3, 8, 8, 2.4),
                (5.8, 5.8, 2.4, 2.4, 0.6),
                (13, 3, 8, 8, 2.4),
                (15.8, 5.8, 2.4, 2.4, 0.6),
                (3, 13, 8, 8, 2.4),
                (5.8, 15.8, 2.4, 2.4, 0.6),
                (13, 13, 3.6, 3.6, 1),
                (17.4, 17.4, 3.6, 3.6, 1),
                (17.8, 13, 3.2, 3.2, 1),
                (13, 17.8, 3.2, 3.2, 1),
            )
        ),
        CALADO,
    ),
    # El de Google Lens: el marco abierto abajo a la derecha, la lente y el punto.
    "lens": trazo(
        "M19.9 11.9V8.6a4.5 4.5 0 0 0-4.5-4.5H8.6a4.5 4.5 0 0 0-4.5 4.5v6.8a4.5 4.5 0 0 0 4.5 4.5h3.3",
        'stroke-width="2.6"',
    )
    + trazo(circulo(12, 12, 3.8) + circulo(17.6, 17.6, 2.1), RELLENO),
    "color": trazo("M13 5l2 2 2.3-2.3a2 2 0 0 1 2.9 2.9L18 10l1 1-2 2-6-6 2-2Z", 'fill="currentColor"')
    + trazo("M12 10l2 2-6.5 6.5-2.5.5.5-2.5Z", 'fill="currentColor" stroke-width="2.6"'),
    "flecha": trazo("M6.5 17.5L15 9", 'stroke-width="3"')
    + trazo("M9 5h10v10Z", 'fill="currentColor" stroke-width="2"'),
    "caja": trazo(caja(3, 4.5, 18, 15, 4.5), RELLENO),
    "letra": trazo(caja(4, 3.5, 16, 5, 2), RELLENO) + trazo(caja(9.3, 6, 5.4, 14.5, 2), RELLENO),
    "difuminar": puntos(),
    "lapiz": trazo(
        "M3.5 20.5l1.2-5L14.5 5.7l3.8 3.8-9.8 9.8ZM15.8 4.4l1-1a2 2 0 0 1 2.8 0l1 1a2 2 0 0 1 0 2.8l-1 1Z",
        'fill="currentColor" stroke-width="1"',
    ),
    "deshacer": trazo("M9 9.5h6a5 5 0 0 1 0 10h-3.5", 'stroke-width="2.8"')
    + trazo("M3.5 9.5L10 4.5v10Z", 'fill="currentColor"'),
    "rehacer": trazo("M15 9.5H9a5 5 0 0 0 0 10h3.5", 'stroke-width="2.8"')
    + trazo("M20.5 9.5L14 4.5v10Z", 'fill="currentColor"'),
    "guardar": trazo(
        "M6 3h10.2a2 2 0 0 1 1.4.6l2.8 2.8a2 2 0 0 1 .6 1.4V18a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3V6a3 3 0 0 1 3-3Z"
        + caja(7.5, 5.5, 8, 3.8, 1)
        + circulo(12, 15, 3),
        CALADO,
    ),
    "copiar": trazo(caja(8, 8, 13, 13, 3.5), RELLENO)
    + trazo("M6 16A3 3 0 0 1 3 13V6a3 3 0 0 1 3-3h7a3 3 0 0 1 3 3H10a4 4 0 0 0-4 4Z", RELLENO),
}


def contorno(dibujo, carpeta):
    """El `d` de un solo camino con todo el icono: los trazos ya con su grosor y lo que se pisa, unido."""
    entrada, salida = carpeta / "entra.svg", carpeta / "sale.svg"
    entrada.write_text(
        '<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24">'
        '<g color="#000" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" '
        f'stroke-linejoin="round">{dibujo}</g></svg>'
    )
    # Los calados ya van marcados con evenodd, así que la unión respeta sus huecos.
    acciones = ["select-all:all", "object-to-path", "object-stroke-to-path"]
    acciones += ["select-all:all", "selection-ungroup"] * 4
    acciones += ["select-all:all", "path-union", "export-plain-svg", f"export-filename:{salida}", "export-do"]
    subprocess.run(["inkscape", str(entrada), f"--actions={';'.join(acciones)}"], check=True, capture_output=True)
    arbol = ET.parse(salida).getroot()
    caminos = arbol.findall(".//{http://www.w3.org/2000/svg}path")
    assert len(caminos) == 1, f"han quedado {len(caminos)} caminos"
    assert not any("transform" in e.attrib for e in arbol.iter()), "han quedado transformaciones"
    return caminos[0].attrib["d"]


def glifo(d):
    pluma = TTGlyphPen(None)
    # En la fuente la `y` crece hacia arriba.
    parse_path(d, TransformPen(Cu2QuPen(pluma, max_err=2, reverse_direction=True), (ESCALA, 0, 0, -ESCALA, 0, EM)))
    return pluma.glyph()


def main():
    with tempfile.TemporaryDirectory() as t:
        glifos = {nombre: glifo(contorno(dibujo, Path(t))) for nombre, dibujo in ICONOS.items()}
    orden = [".notdef", *glifos]
    glifos[".notdef"] = TTGlyphPen(None).glyph()
    f = FontBuilder(EM, isTTF=True)
    f.setupGlyphOrder(orden)
    f.setupCharacterMap({0xE000 + i: nombre for i, nombre in enumerate(ICONOS)})
    f.setupGlyf(glifos)
    f.setupHorizontalMetrics({n: (EM, getattr(f.font["glyf"][n], "xMin", 0)) for n in orden})
    f.setupHorizontalHeader(ascent=EM, descent=0)
    f.setupNameTable({"familyName": "Iconos de irishot", "styleName": "Regular"})
    f.setupOS2(sTypoAscender=EM, sTypoDescender=0, sTypoLineGap=0, usWinAscent=EM, usWinDescent=0)
    f.setupPost()
    # Sin la hora, para que salga el mismo archivo cada vez.
    f.font["head"].created = f.font["head"].modified = 0
    f.font.recalcTimestamp = False
    f.save(DESTINO)
    print(f"{DESTINO}: {len(ICONOS)} iconos")


if __name__ == "__main__":
    main()
