//! action ของแอป (ใช้กับ keymap และ settings)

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
        ToggleStar
    ]
);
