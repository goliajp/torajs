// Event (DOM Standard §2.2): the constructor's init dictionary, the
// attributes before any dispatch, the phase constants on the interface
// and on its prototype, `isTrusted` as the one own property
// ([LegacyUnforgeable]), and preventDefault only on a cancelable event.
const plain = new Event("ping");
console.log(plain.type, plain.bubbles, plain.cancelable, plain.composed);
console.log(plain.target, plain.currentTarget, plain.srcElement, plain.eventPhase);
console.log(plain.isTrusted, plain.defaultPrevented, plain.returnValue, plain.cancelBubble);
console.log(typeof plain.timeStamp, plain.timeStamp >= 0);
console.log(Object.keys(plain));
console.log(plain.composedPath().length);

console.log(Event.NONE, Event.CAPTURING_PHASE, Event.AT_TARGET, Event.BUBBLING_PHASE);
console.log(plain.NONE, plain.CAPTURING_PHASE, plain.AT_TARGET, plain.BUBBLING_PHASE);

plain.preventDefault();
console.log("not cancelable:", plain.defaultPrevented, plain.returnValue);

const init = new Event("pong", { bubbles: true, cancelable: true, composed: true });
console.log(init.type, init.bubbles, init.cancelable, init.composed);
init.preventDefault();
console.log("cancelable:", init.defaultPrevented, init.returnValue);

const viaReturnValue = new Event("rv", { cancelable: true });
viaReturnValue.returnValue = false;
console.log("returnValue = false:", viaReturnValue.defaultPrevented);

const stopped = new Event("s");
stopped.cancelBubble = true;
console.log("cancelBubble:", stopped.cancelBubble);
stopped.cancelBubble = false;
console.log("cannot unset:", stopped.cancelBubble);

console.log(String(plain));
console.log(Object.prototype.toString.call(plain));
console.log(plain instanceof Event);

class Custom extends Event {
  detail: number;
  constructor(detail: number) {
    super("custom", { cancelable: true });
    this.detail = detail;
  }
}
const c = new Custom(7);
console.log(c.type, c.detail, c.cancelable, c instanceof Event, c instanceof Custom);
