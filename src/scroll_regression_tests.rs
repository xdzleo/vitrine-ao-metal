use super::*;

fn navigate(pending: Pending, ui: &mut UiState, lib: &mut library::Library, visible: &[u32], grid: &layout::Grid) {
    apply_input(&pending,ui,lib,visible,grid,&mut true,&mut None,&mut None,&mut None,&mut None,&mut None);
}

fn header_geometry(list: &layout::QuadList) -> Vec<u32> {
    list.as_slice().iter().take_while(|q| q.params[2] < layout::mode::CLIP_GRID)
        .flat_map(|q|[q.rect,q.fill,q.border,q.params,q.uv].into_iter().flatten().map(f32::to_bits)).collect()
}

#[test]
fn abrir_voltar_e_rolar_recorta_toda_a_grade_sem_alterar_o_cabecalho() {
    for (width,height) in [(1280.0,720.0),(2560.0,1440.0),(3840.0,2160.0)] {
        let (atlas,fonts)=build_atlas(width).unwrap();
        let theme=Theme::omakade_dark();
        let mut lib=library::placeholder(60);
        lib.cover.fill(0);
        let visible=lib.sorted_by_title();
        let grid=layout::grid_of(width,height,visible.len());
        let mut arena=arena::Arena::with_capacity(ARENA_BYTES);
        let mut ui=UiState::default();
        let original={
            let list=layout::build(&arena,MAX_QUADS,&theme,&atlas,&fonts,&lib,&visible,&ui,width,height).unwrap();
            header_geometry(&list)
        };
        navigate(Pending{accept:true,..Default::default()},&mut ui,&mut lib,&visible,&grid);
        assert!(ui.screen == layout::Screen::Detail);
        arena.reset();
        let detail=layout::build(&arena,MAX_QUADS,&theme,&atlas,&fonts,&lib,&visible,&ui,width,height).unwrap();
        assert!(detail.as_slice().iter().all(|q|q.params[2] < layout::mode::CLIP_GRID), "ficha não herda recorte da grade");
        navigate(Pending{back:true,..Default::default()},&mut ui,&mut lib,&visible,&grid);
        assert!(ui.screen == layout::Screen::Library);
        navigate(Pending{down:3,..Default::default()},&mut ui,&mut lib,&visible,&grid);
        assert!(ui.scroll > 0.0);
        arena.reset();
        let list=layout::build(&arena,MAX_QUADS,&theme,&atlas,&fonts,&lib,&visible,&ui,width,height).unwrap();
        assert_eq!(original,header_geometry(&list));
        let clip=layout::mode::CLIP_GRID;
        let quads=list.as_slice();
        assert!(quads.iter().any(|q|q.params[2]>=clip && q.rect[1]<grid.y), "exercita uma linha cruzando o topo");
        assert!(quads.iter().any(|q|q.params[2]==clip+layout::mode::GLYPH), "letras também precisam de recorte");
        assert!(quads.iter().filter(|q|q.params[2]==layout::mode::COVER || q.params[2]==clip+layout::mode::COVER)
            .all(|q|q.params[2]>=clip), "nenhuma capa da grade pode pintar no cabeçalho");
        let clipped_end=quads.iter().rposition(|q|q.params[2]>=clip).unwrap();
        assert!(clipped_end+1<quads.len(), "rodapé é desenhado fora do recorte");
        assert_eq!(std::mem::size_of::<layout::Quad>(),80);
    }
}
