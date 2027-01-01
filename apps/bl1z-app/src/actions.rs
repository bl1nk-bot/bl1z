//! action ของแอป (ใช้กับ keymap ใน settings)

use gpui::actions;

actions!(
    bl1z,
    [
        AcceptCompletion,
        AcceptOrIndent,
        AcceptOrNewline,
        NextBookmark,
        OpenDaily,
        PrevBookmark,
        SelectNext,
        SaveDocument,
        SelectPrev,
        ToggleBookmark,
        ToggleBreakpoint,
        ToggleFind,
        TogglePreview,
        ToggleTable,
        ToggleStar
    ]
);
