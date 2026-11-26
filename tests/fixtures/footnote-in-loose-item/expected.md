A definition after the only paragraph of the only item[^a]:

- a

  <!-- -->

A definition before it[^b]:

- b

  <!-- -->

Ordered, in a quote[^c]:

> 3. c
>
>    <!-- -->

A task item[^d]:

- [ ] d

  <!-- -->

A blank below a lone checkbox already keeps the list loose[^q]:

- [ ]

  q

Two definitions[^e][^f]:

- e

  <!-- -->

An unused definition is removed:

- g

  <!-- -->

Nested, inside a tight item[^h]:

- outer
  - h

    <!-- -->
- next

Inside a definition that moves too[^i][^j]:

- i

  <!-- -->

More than one item keeps the blank between items[^k]:

- k

- l

Two blocks left keep the blank between them[^m]:

- m

  n

A code block alone renders the same either way[^o]:

- ```sh
  o
  ```

A comment already there stays:

- p

  <!-- -->

[^a]: Last block.

[^b]: First block.

[^c]: In a quote.

[^d]: Task.

[^q]: Below a checkbox.

[^e]: One.

[^f]: Two.

[^h]: Nested.

[^i]: Outer.

    - j

      <!-- -->

[^j]: Inner.

[^k]: Many items.

[^m]: Middle.

[^o]: After code.
