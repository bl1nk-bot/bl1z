//! action ของแอป (ใช้กับ keymap ใน settings)

use gpui::actions;

actions!(
    mylist,
    [
        AcceptCompletion,
        AcceptOrIndent,
        AcceptOrNewline,
        NextBookmark,
        PrevBookmark,
        SelectNext,
        SelectPrev,
        ToggleBookmark,
        ToggleBreakpoint,
        ToggleFind,
        ToggleTable,
        ToggleStar
    ]
);
