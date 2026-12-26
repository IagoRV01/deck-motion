//! El fondo de escritorio en memoria, para los widgets y para cuando no se puede capturar.

use crate::{sistema, sistema::Zona, vidrio::Fondo};
use std::{cell::RefCell, rc::Rc};

thread_local!(static FONDO: RefCell<Option<Rc<Fondo>>> = const { RefCell::new(None) });

pub fn actual() -> Rc<Fondo> {
    FONDO.with(|f| f.borrow_mut().get_or_insert_with(|| Rc::new(sistema::fondo_escritorio())).clone())
}

/// Se vuelve a cargar la próxima vez que haga falta.
pub fn olvidar() {
    FONDO.with(|f| *f.borrow_mut() = None);
}

pub fn recorte(r: &Zona) -> Fondo {
    let f = actual();
    let (w, h) = ((r.right - r.left) as usize, (r.bottom - r.top) as usize);
    let dentro = |v: i32, max: usize| v.clamp(0, max as i32 - 1) as usize;
    let mut px = Vec::with_capacity(w * h);
    for y in r.top..r.bottom {
        let fila = dentro(y, f.h) * f.w;
        px.extend((r.left..r.right).map(|x| f.px[fila + dentro(x, f.w)]));
    }
    Fondo::nuevo(r.left, r.top, w, h, px)
}
