// expect: total=4 functions=2 Button=1 Card=3
// rules: structural nesting
const Button = (props) => <b>{props.a ? 1 : 2}</b>;        // +1

function Card(p) {
  if (p.a) {                                                // +1
    return <i>{p.b ? 1 : 2}</i>;                            // +1 +1
  }
  return null;
}
