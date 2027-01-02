//! Dibujo del texto del fondo.

use relm4::gtk::{self, gdk, graphene, pango, prelude::*};

use super::ajustes::a_rgba;
use crate::configuracion::{Formato, Tramo};

/// El texto se compone siempre sobre este tamaño y luego se escala entero. Así las
/// líneas se parten igual en la muestra y en el Reproductor.
const LIENZO: (f64, f64) = (960.0, 540.0);
/// Espacio libre a cada lado.
const MARGEN: f64 = 40.0;

/// Dibuja el texto centrado. Si no cabe a lo alto, lo reduce.
pub fn dibujar(
    snapshot: &gtk::Snapshot,
    contexto: &pango::Context,
    tramos: &[Tramo],
    area: (f64, f64),
) {
    if tramos.is_empty() {
        return;
    }
    contexto.set_round_glyph_positions(false);
    let texto = pango::Layout::new(contexto);
    let ancho = LIENZO.0 - 2.0 * MARGEN;
    texto.set_width((ancho * f64::from(pango::SCALE)) as i32);
    texto.set_wrap(pango::WrapMode::WordChar);
    texto.set_alignment(pango::Alignment::Center);

    let mut contenido = String::new();
    let atributos = pango::AttrList::new();
    for tramo in tramos {
        let inicio = contenido.len() as u32;
        contenido.push_str(&tramo.texto);
        let fin = contenido.len() as u32;
        let [r, g, b] = tramo.formato.color.0.map(|c| u16::from(c) * 257);
        let poner = |mut atributo: pango::Attribute| {
            atributo.set_start_index(inicio);
            atributo.set_end_index(fin);
            atributos.insert(atributo);
        };
        poner(pango::AttrFontDesc::new(&descripcion(&tramo.formato, 1.0)).upcast());
        poner(pango::AttrColor::new_foreground(r, g, b).upcast());
        if tramo.formato.subrayado {
            poner(pango::AttrInt::new_underline(pango::Underline::Single).upcast());
        }
    }
    // Las líneas vacías del final lo dejarían descentrado.
    texto.set_text(contenido.trim_end());
    texto.set_attributes(Some(&atributos));

    let alto = f64::from(texto.pixel_size().1).max(1.0);
    let reducir = ((LIENZO.1 - 2.0 * MARGEN) / alto).min(1.0);
    let escala = (area.0 / LIENZO.0).min(area.1 / LIENZO.1) * reducir;

    snapshot.save();
    snapshot.translate(&graphene::Point::new(
        (area.0 / 2.0) as f32,
        (area.1 / 2.0) as f32,
    ));
    snapshot.scale(escala as f32, escala as f32);
    snapshot.translate(&graphene::Point::new(
        (-ancho / 2.0) as f32,
        (-alto / 2.0) as f32,
    ));
    snapshot.append_layout(&texto, &gdk::RGBA::WHITE);
    snapshot.restore();
}

/// Tipografía de un formato, con el tamaño multiplicado por `escala`.
pub fn descripcion(formato: &Formato, escala: f64) -> pango::FontDescription {
    let mut fuente = pango::FontDescription::new();
    fuente.set_family(&formato.fuente);
    fuente.set_absolute_size(f64::from(formato.tamano) * escala * f64::from(pango::SCALE));
    fuente.set_weight(if formato.negrita {
        pango::Weight::Bold
    } else {
        pango::Weight::Normal
    });
    fuente.set_style(if formato.cursiva {
        pango::Style::Italic
    } else {
        pango::Style::Normal
    });
    fuente
}

/// Etiqueta con la que el editor muestra un formato.
pub fn etiqueta(formato: &Formato, escala: f64) -> gtk::TextTag {
    gtk::TextTag::builder()
        .font_desc(&descripcion(formato, escala))
        .foreground_rgba(&a_rgba(formato.color))
        .underline(if formato.subrayado {
            pango::Underline::Single
        } else {
            pango::Underline::None
        })
        .build()
}
