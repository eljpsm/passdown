A language keeps its escapes and references, so it reads the same next time:

``` a\\*
x
```

``` a&amp;amp;b
x
```

A line break stays a reference, so the code keeps its lines:

```rust&#10;x
code
```

Non-ASCII whitespace stays part of it:

``` rust 
x
```

A plain one is unchanged:

```rust
x
```
