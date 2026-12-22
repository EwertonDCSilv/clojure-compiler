;; A protocol without an implementation for the exact emulated JDK class
;; dispatches to the nearest superclass that has one, as on the JVM, and an
;; exact class keeps precedence (#1056).
(defprotocol Source (source [x]))

(extend-type java.io.PushbackReader Source (source [_] :pushback))
(extend-type java.io.Reader Source (source [_] :reader))

(defprotocol Exact (exact [x]))

(extend-protocol Exact
  java.io.Reader (exact [_] :reader)
  clojure.lang.LineNumberingPushbackReader (exact [_] :line-numbering))

(defprotocol Only (only [x]))

(extend java.io.Reader Only {:only (fn [_] :reader-only)})

(let [string-reader (java.io.StringReader. "a")
      pushback (java.io.PushbackReader. (java.io.StringReader. "b"))
      line-numbering (clojure.lang.LineNumberingPushbackReader. (java.io.StringReader. "c"))]
  (prn (source string-reader) (source pushback) (source line-numbering))
  (prn (exact string-reader) (exact pushback) (exact line-numbering))
  (prn (only string-reader) (only line-numbering))
  (prn (satisfies? Source line-numbering) (satisfies? Exact pushback) (satisfies? Only "x")))
