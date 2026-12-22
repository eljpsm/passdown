An enable comment right after a table ends the region:

<!-- passdown-disable -->
<table>
<tr><td>a   b</td></tr>
</table>

*   kept   as typed

<table>
<tr><td>c</td></tr>
</table>
<!-- passdown-enable -->

*   formatted   again

A disable comment right after HTML opens one:

<p>x</p>
<!-- passdown-disable -->

*   kept   as typed

<!-- passdown-enable -->

*   formatted   again
