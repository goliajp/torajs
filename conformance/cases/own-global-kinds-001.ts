// A module's own class of each name an injected class would take leaves
// the built-in class on the global object, read through a cast.
class ReadableStream {}
class ReadableStreamDefaultReader {}
class ReadableStreamDefaultController {}
class WritableStream {}
class WritableStreamDefaultWriter {}
class WritableStreamDefaultController {}
class TransformStream {}
class TransformStreamDefaultController {}
class TextEncoderStream {}
class TextDecoderStream {}
class CompressionStream {}
class DecompressionStream {}
class CountQueuingStrategy {}
class ByteLengthQueuingStrategy {}
class Event {}
class EventTarget {}
class AbortSignal {}
class AbortController {}
class CustomEvent {}
class ErrorEvent {}
class PromiseRejectionEvent {}
class MessageEvent {}
class MessagePort {}
class MessageChannel {}
class Blob {}
class File {}
class PerformanceEntry {}
class PerformanceMark {}
class PerformanceMeasure {}
console.log("ReadableStream", typeof (globalThis as any).ReadableStream, (globalThis as any).ReadableStream === (ReadableStream as any));
console.log("ReadableStreamDefaultReader", typeof (globalThis as any).ReadableStreamDefaultReader, (globalThis as any).ReadableStreamDefaultReader === (ReadableStreamDefaultReader as any));
console.log("ReadableStreamDefaultController", typeof (globalThis as any).ReadableStreamDefaultController, (globalThis as any).ReadableStreamDefaultController === (ReadableStreamDefaultController as any));
console.log("WritableStream", typeof (globalThis as any).WritableStream, (globalThis as any).WritableStream === (WritableStream as any));
console.log("WritableStreamDefaultWriter", typeof (globalThis as any).WritableStreamDefaultWriter, (globalThis as any).WritableStreamDefaultWriter === (WritableStreamDefaultWriter as any));
console.log("WritableStreamDefaultController", typeof (globalThis as any).WritableStreamDefaultController, (globalThis as any).WritableStreamDefaultController === (WritableStreamDefaultController as any));
console.log("TransformStream", typeof (globalThis as any).TransformStream, (globalThis as any).TransformStream === (TransformStream as any));
console.log("TransformStreamDefaultController", typeof (globalThis as any).TransformStreamDefaultController, (globalThis as any).TransformStreamDefaultController === (TransformStreamDefaultController as any));
console.log("TextEncoderStream", typeof (globalThis as any).TextEncoderStream, (globalThis as any).TextEncoderStream === (TextEncoderStream as any));
console.log("TextDecoderStream", typeof (globalThis as any).TextDecoderStream, (globalThis as any).TextDecoderStream === (TextDecoderStream as any));
console.log("CompressionStream", typeof (globalThis as any).CompressionStream, (globalThis as any).CompressionStream === (CompressionStream as any));
console.log("DecompressionStream", typeof (globalThis as any).DecompressionStream, (globalThis as any).DecompressionStream === (DecompressionStream as any));
console.log("CountQueuingStrategy", typeof (globalThis as any).CountQueuingStrategy, (globalThis as any).CountQueuingStrategy === (CountQueuingStrategy as any));
console.log("ByteLengthQueuingStrategy", typeof (globalThis as any).ByteLengthQueuingStrategy, (globalThis as any).ByteLengthQueuingStrategy === (ByteLengthQueuingStrategy as any));
console.log("Event", typeof (globalThis as any).Event, (globalThis as any).Event === (Event as any));
console.log("EventTarget", typeof (globalThis as any).EventTarget, (globalThis as any).EventTarget === (EventTarget as any));
console.log("AbortSignal", typeof (globalThis as any).AbortSignal, (globalThis as any).AbortSignal === (AbortSignal as any));
console.log("AbortController", typeof (globalThis as any).AbortController, (globalThis as any).AbortController === (AbortController as any));
console.log("CustomEvent", typeof (globalThis as any).CustomEvent, (globalThis as any).CustomEvent === (CustomEvent as any));
console.log("ErrorEvent", typeof (globalThis as any).ErrorEvent, (globalThis as any).ErrorEvent === (ErrorEvent as any));
console.log("PromiseRejectionEvent", typeof (globalThis as any).PromiseRejectionEvent, (globalThis as any).PromiseRejectionEvent === (PromiseRejectionEvent as any));
console.log("MessageEvent", typeof (globalThis as any).MessageEvent, (globalThis as any).MessageEvent === (MessageEvent as any));
console.log("MessagePort", typeof (globalThis as any).MessagePort, (globalThis as any).MessagePort === (MessagePort as any));
console.log("MessageChannel", typeof (globalThis as any).MessageChannel, (globalThis as any).MessageChannel === (MessageChannel as any));
console.log("Blob", typeof (globalThis as any).Blob, (globalThis as any).Blob === (Blob as any));
console.log("File", typeof (globalThis as any).File, (globalThis as any).File === (File as any));
console.log("PerformanceEntry", typeof (globalThis as any).PerformanceEntry, (globalThis as any).PerformanceEntry === (PerformanceEntry as any));
console.log("PerformanceMark", typeof (globalThis as any).PerformanceMark, (globalThis as any).PerformanceMark === (PerformanceMark as any));
console.log("PerformanceMeasure", typeof (globalThis as any).PerformanceMeasure, (globalThis as any).PerformanceMeasure === (PerformanceMeasure as any));
