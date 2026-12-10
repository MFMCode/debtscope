// expect: total=4 functions=2 Button=3 Plain=1
// rules: structural nesting
export function Button(props: { a: boolean; b: boolean }) {
  if (props.a) {                                        // +1
    return <button>{props.b ? "x" : "y"}</button>;      // +1 +1 (dentro del if)
  }
  return <div />;
}

const Plain = (props: { a: boolean }) => <p>{props.a ? 1 : 2}</p>;    // una flecha de nivel superior: +1
