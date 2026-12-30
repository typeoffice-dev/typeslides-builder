"""The placeholder shape of these decks, and the master they hold it on."""

import re

from pptx_deck import MASTER_C, Deck, colours, fonts, formats

MASTER = "ppt/slideMasters/slideMaster1.xml"


def themed_deck(face):
    deck = Deck()
    deck.theme(colours("M", MASTER_C), fonts("M", face), formats("M"), pictured="master")
    return deck


def empty_master(deck):
    """Takes the base deck's own placeholders off the master, which come before any added to it."""
    xml, count = re.subn(r"<p:sp>.*?</p:sp>", "", deck.files[MASTER].decode(), flags=re.S)
    assert count >= 5, count
    deck.files[MASTER] = xml.encode()


def solid(colour):
    return f'<a:solidFill><a:srgbClr val="{colour}"/></a:solidFill>'


def placeholder(ident, kind, idx, properties, text):
    """A placeholder of type `kind` and index `idx`, either left out when None."""
    of = f' type="{kind}"' if kind else ""
    of += f' idx="{idx}"' if idx is not None else ""
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="{ident}" name="{kind or "none"} {idx}"/><p:cNvSpPr>'
            f'<a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph{of}/></p:nvPr></p:nvSpPr><p:spPr>{properties}</p:spPr>'
            f'<p:txBody>{text}</p:txBody></p:sp>')


def run(said, properties="", letters=""):
    return f'<a:p>{properties}<a:r><a:rPr lang="en-US"{letters}/><a:t>{said}</a:t></a:r></a:p>'


def label(layout, kind, idx):
    return f"L{layout} {kind or 'no type'} {idx if idx is not None else 'no idx'}"
