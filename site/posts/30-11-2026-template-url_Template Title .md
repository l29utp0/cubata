<figure class="image">
  <a href="./images/templateimage.png" target="_blank" rel="noopener noreferrer">
    <img src="./images/templateimage.png" alt="">
  </a>
  <figcaption>The Fabulous Baron Munchausen (1962)</figcaption>
</figure>

A quick tour of the Markdown cubata renders. Raw HTML such as the figure above is passed through;
everything below uses supported syntax.

## Basic formatting

**bold**, *italic*, ~~strikethrough~~, `inline code`, and 2^10^ superscript.

> A blockquote with
> multiple lines.

---

## Lists

### Unordered

- Apples
- Bananas
- Grapes

### Ordered

1. First
2. Second
3. Third

### Tasks

- [x] Item 1 done
- [ ] Item 2 not done

---

## Links

- Autolink: https://example.com
- Page: [Home](./index)
- Page: [Archive](./archive)
- Post: [Template post](./posts/30-11-2026-Template)
- Parent-relative: [About](../about)

Links are written relative to the site root (`./about`). Cubata appends `.html` and makes them
root-absolute, so `./about` in a post points at `/about.html`. Targets that already have an
extension, such as images or `.html` files, are left alone.

---

## Images

![Logo](./images/logo.png)

---

## Tables

| Name | Age | City |
|------|----:|------|
| Jim  |  21 | New York |
| Ana  |  33 | London |
| Ben  |  55 | Tokyo |

---

## Footnotes

Here is a sentence with a footnote reference.[^1]  
Another note here.[^long]

[^1]: Short reference
[^long]: A longer footnote explanation.

---

## Definition list

Term

: Definition of term

Another Term

: Another definition

---

## Math

Inline: $x^2 + 2x - 8 = 0$

$$
\int_0^1 x^2\,dx = \frac{1}{3}
$$

Math is parsed into markup; add MathJax to your header if you want it typeset.

---

## Code blocks

```rust
fn main() {
    println!("Hello world");
}
```

```javascript
function greet() {
    console.log("Hello from JS");
}
```

---

## Headings

### Parent

#### Child

##### Grandchild

---

## Quote, code, and list

> Steps:
>
> 1. Install
> 2. Import
> 3. Use
>
> ```
> cargo run -- ./my-site
> ```

---

## Escaping

Use \* to show literal asterisks.

```
*not italic*  \*literally stars\*
```

---

## Emoji

Unicode works as plain text: 🙂 🚩
