# Homepage design QA

Compared [shadcn/ui](https://ui.shadcn.com/) and [Ubi UI](http://127.0.0.1:4318/) in the in-app browser using the production export. Browser screenshots were inspected inline in the session and have no persistent file path.

| Dark theme | CSS viewport | Reference pixels | Ubi pixels | Device scale |
| --- | --- | --- | --- | --- |
| Desktop | 1280 x 720 | 1280 x 720 | 1280 x 720 | 1 |
| Phone | 390 x 844 | 390 x 844 | 390 x 844 | 1 |

Compared each pair at native density without resampling. Desktop shows a centered single-line heading and three columns with matching top edges. Phone shows a two-line heading, four lines of supporting text and two columns. Both Ubi views fit without horizontal scrolling.

## Iterations

1. The first desktop render had low-contrast supporting copy, extra button outlines and an off-center search icon. Applied foreground color, renamed the conflicting outline class and corrected input margin specificity. Also adjusted header spacing above the cards and button height.
2. In the rebuilt first row, the search icon centers in the field, buttons have a single subtle border, and the paragraph matches the heading area's contrast. The chart and QR panel align with the form. Mobile cards start about five pixels higher than the reference and have different heights because the controls are live. Remaining P3 differences include copy length, navigation labels, QR pattern and card details.

## Behavior

Checked theme switching, alert dialog cancellation, Examples navigation, View Components and the Button Native tab's copyable Cargo command. No errors appeared in the local homepage console check. The dashboard uses local demonstration data. Native desktop execution was outside this visual check.

Final result: passed
