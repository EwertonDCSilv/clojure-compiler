;; Protocols extend exception classes and dispatch through their hierarchy,
;; the most specific extension first and Object last, as failjure extends
;; HasFailed to Exception and Object (#1131).
(ns main)

(defprotocol Failed
  (failed? [x])
  (message [x]))

(extend-protocol Failed
  Object
  (failed? [_] false)
  (message [x] (str "ok: " x))

  Exception
  (failed? [_] true)
  (message [e] (str "exception: " (.getMessage e)))

  IllegalArgumentException
  (message [e] (str "illegal: " (.getMessage e))))

(extend-type Throwable
  Failed
  (failed? [_] :throwable)
  (message [_] "throwable"))

(prn (failed? 1) (message 1))
(prn (failed? (Exception. "a")) (message (Exception. "a")))
(prn (failed? (RuntimeException. "b")) (message (RuntimeException. "b")))
(prn (failed? (ex-info "c" {})) (message (ex-info "c" {})))
(prn (message (IllegalArgumentException. "d")) (message (NumberFormatException. "e")))
(prn (failed? (Error. "f")) (message (StackOverflowError.)))
(prn (satisfies? Failed (Exception. "g")) (satisfies? Failed (Error. "h")))
