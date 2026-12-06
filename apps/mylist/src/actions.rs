//! action ของแอป (ใช้กับ keymap ใน settings)

use gpui::actions;

actions!(
    mylist,
    [
        AcceptCompletion,
        AcceptOrIndent,
        AcceptOrNewline,
        SelectNext,
        SelectPrev,
        ToggleStar
    ]
);
