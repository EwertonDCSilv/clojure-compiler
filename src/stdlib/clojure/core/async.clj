;; Compiler-owned native `clojure.core.async` namespace: the single-threaded
;; subset of ADR-0023 (#369).
;;
;; A channel is a host object of class
;; `clojure.core.async.impl.channels.ManyToManyChannel` (an instance of `ReadPort`
;; and `WritePort`) whose slot 0 holds its state map: `:capacity` (0 for an
;; unbuffered channel), `:buffer`, `:takes` (pending take callbacks), `:puts`
;; (pending `[value callback]` pairs) and `:closed?`; the three queues are
;; PersistentQueues.
;;
;; There are no threads. Callbacks that the JVM would run on its dispatch pool are
;; appended to one FIFO dispatch queue, which runs only at yield points: `<!!`
;; and `>!!` run it until their own operation completes, and the compiled program
;; runs it to empty after its last top-level form (`__run-pending!`). A yield
;; point that empties the queue without completing throws IllegalStateException
;; (deadlock) rather than hanging.
;;
;; `go` is not a function: the analyzer, and the bootstrap interpreter in
;; `clojure-native run` and macro bodies (#1247), rewrite each `(go body...)`
;; in continuation-passing style into calls of `__go`, `__take`, `__put` and
;; `__bounce` (see the `go_blocks` module of `clojure-expand`). `<!` and `>!` called
;; outside `go` throw the JVM's assertion message. Not provided: `thread`,
;; `alts!`, `timeout`, buffer constructors, transducers, `pipe`, `mult`, `pub`,
;; `mix` and `pipeline`; their names do not resolve. Dynamic bindings are not
;; captured by `go` or callbacks: a dispatched function sees the bindings in
;; effect when it runs.
(ns clojure.core.async
  (:require clojure.core.async.impl.protocols)
  (:import (clojure.lang PersistentQueue)))

;; -- Dispatch queue -----------------------------------------------------------

;; INVARIANT: the one process-wide queue of zero-argument functions waiting to
;; run, oldest first. Only `dispatch!` appends and only `run-next!` removes; the
;; runtime is single-threaded, so no other synchronization exists.
(def ^:private dispatch-queue
  (atom PersistentQueue/EMPTY))

(defn- dispatch!
  "Appends the zero-argument function `f` to the dispatch queue and returns nil."
  [f]
  (swap! dispatch-queue conj f)
  nil)

(defn- report-uncaught
  "Prints `e` to `*err*` as the JVM's default handler does for an exception that
  escapes a dispatch thread (first line only; there is no stack trace)."
  [e]
  (binding [*out* *err*]
    (println (str "Exception in thread \"async-dispatch-1\" " e))))

(defn- run-next!
  "Runs the oldest queued function, reporting an exception that escapes it, and
  returns true; returns false when the queue is empty."
  []
  (let [queue @dispatch-queue]
    (if (empty? queue)
      false
      (let [f (peek queue)]
        (reset! dispatch-queue (pop queue))
        (try
          (f)
          (catch Throwable e
            (report-uncaught e)))
        true))))

(defn- run-until!
  "Runs queued functions until `(done?)` is true. Throws IllegalStateException
  naming operation `op` when the queue empties first, since no queued work can
  complete the operation (deadlock)."
  [done? op]
  (loop []
    (cond
      (done?) nil
      (run-next!) (recur)
      :else (throw (IllegalStateException.
                    (str op ": nenhuma tarefa pendente pode completar a operação"
                         " (deadlock em core.async de thread única)"))))))

(defn __run-pending!
  "Internal: runs the dispatch queue until it is empty. The compiled program calls
  it after its last top-level form when it loads this namespace (ADR-0023)."
  []
  (loop []
    (when (run-next!)
      (recur))))

;; -- Channels -----------------------------------------------------------------

(defn- channel-state
  "The state map of channel `port`."
  [port]
  (__cljn-host-object-slot port 0))

(defn- set-channel-state!
  "Replaces the state map of channel `port` with `state`."
  [port state]
  (__cljn-host-object-set! port 0 state))

(defn chan
  "Returns a new channel: unbuffered with no argument or `0`, else with a fixed
  buffer of `n` items. Buffer objects (`dropping-buffer`, `sliding-buffer`) and
  transducers are not supported natively."
  ([] (chan 0))
  ([n]
   (when-not (and (int? n) (<= 0 n))
     (throw (ex-info "chan: só um tamanho de buffer inteiro não negativo é suportado"
                     {:kind :unsupported :buffer n})))
   (__cljn-host-object 'clojure.core.async.impl.channels.ManyToManyChannel
                       [{:capacity n
                         :buffer PersistentQueue/EMPTY
                         :takes PersistentQueue/EMPTY
                         :puts PersistentQueue/EMPTY
                         :closed? false}])))

(defn- check-pending
  "Throws the JVM's assertion message when `queue` of pending `kind` (\"puts\" or
  \"takes\") already holds MAX-QUEUE-SIZE entries."
  [queue kind]
  (when (<= clojure.core.async.impl.protocols/MAX-QUEUE-SIZE (count queue))
    (throw (ex-info (str "Assert failed: No more than 1024 pending " kind
                         " are allowed on a single channel."
                         (when (= kind "puts") " Consider using a windowed buffer.")
                         "\n(< (.size " kind ") impl/MAX-QUEUE-SIZE)")
                    {:kind :assertion-error}))))

(defn- complete
  "Calls `fn1` with `v` now when `on-caller?`, else queues the call; nil `fn1` is
  ignored."
  [fn1 v on-caller?]
  (when fn1
    (if on-caller?
      (fn1 v)
      (dispatch! (fn [] (fn1 v))))))

(defn- offer!
  "Delivers the `:val` of put request `req` to the oldest pending take, else
  buffers it, else queues it as a pending put, given the channel's current state
  `s`; the request's `:fn1` then receives true as `complete` does."
  [port s {:keys [val fn1 on-caller?]}]
  (let [takes (:takes s)]
    (cond
      (not (empty? takes))
      (let [taker (peek takes)]
        (set-channel-state! port (assoc s :takes (pop takes)))
        (dispatch! (fn [] (taker val)))
        (complete fn1 true on-caller?))

      (< (count (:buffer s)) (:capacity s))
      (do (set-channel-state! port (update s :buffer conj val))
          (complete fn1 true on-caller?))

      :else
      (do (check-pending (:puts s) "puts")
          (set-channel-state! port (update s :puts conj [val fn1]))))))

(defn put!
  "Puts `val` on channel `port` without blocking and returns false when `port` is
  closed, else true, also when the put stays pending. `fn1`, if given, receives
  that result: now when the put completes at once and `on-caller?` (default
  true), else later through the dispatch queue. Putting nil throws
  IllegalArgumentException; more than 1024 pending puts throw the JVM's assertion
  message."
  ([port val] (put! port val nil true))
  ([port val fn1] (put! port val fn1 true))
  ([port val fn1 on-caller?]
   (when (nil? val)
     (throw (IllegalArgumentException. "Can't put nil on channel")))
   (let [s (channel-state port)]
     (if (:closed? s)
       (do (complete fn1 false on-caller?)
           false)
       (do (offer! port s {:val val :fn1 fn1 :on-caller? on-caller?})
           true)))))

(defn- accept-pending-put!
  "Moves the oldest pending put of state `s` into the buffer, when there is one,
  stores the state and queues the put's callback with true."
  [port s]
  (let [puts (:puts s)]
    (if (empty? puts)
      (set-channel-state! port s)
      (let [[val put-cb] (peek puts)]
        (set-channel-state! port (assoc s :puts (pop puts) :buffer (conj (:buffer s) val)))
        (complete put-cb true false)))))

(defn- take-from-puts!
  "Takes the value of the oldest pending put of unbuffered state `s`, queues the
  put's callback with true and returns the value."
  [port s]
  (let [puts (:puts s)
        [val put-cb] (peek puts)]
    (set-channel-state! port (assoc s :puts (pop puts)))
    (complete put-cb true false)
    val))

(defn take!
  "Takes a value from channel `port` without blocking and returns nil. `fn1`
  receives the value, or nil once `port` is closed and drained: now when a value
  is available and `on-caller?` (default true), else later through the dispatch
  queue. More than 1024 pending takes throw the JVM's assertion message."
  ([port fn1] (take! port fn1 true))
  ([port fn1 on-caller?]
   (let [s (channel-state port)
         buffer (:buffer s)]
     (cond
       (not (empty? buffer))
       (do (accept-pending-put! port (assoc s :buffer (pop buffer)))
           (complete fn1 (peek buffer) on-caller?))

       (not (empty? (:puts s)))
       (complete fn1 (take-from-puts! port s) on-caller?)

       (:closed? s)
       (complete fn1 nil on-caller?)

       :else
       (do (check-pending (:takes s) "takes")
           (set-channel-state! port (update s :takes conj fn1)))))
   nil))

(defn close!
  "Closes channel `port` and returns nil. Buffered values and pending puts can
  still be taken; pending takes receive nil through the dispatch queue. Closing a
  closed channel does nothing."
  [port]
  (let [s (channel-state port)]
    (when-not (:closed? s)
      (set-channel-state! port (assoc s :closed? true :takes PersistentQueue/EMPTY))
      (doseq [taker (:takes s)]
        (dispatch! (fn [] (taker nil))))))
  nil)

(defn <!!
  "Takes a value from channel `port`, running the dispatch queue until one is
  available, and returns it, or nil once `port` is closed and drained. Throws
  IllegalStateException when the queue empties first (deadlock)."
  [port]
  (let [done (volatile! false)
        result (volatile! nil)]
    (take! port (fn [v]
                  (vreset! result v)
                  (vreset! done true)))
    (run-until! (fn [] @done) "<!!")
    @result))

(defn >!!
  "Puts `val` on channel `port`, running the dispatch queue until the put
  completes, and returns true, or false when `port` is closed. Throws
  IllegalStateException when the queue empties first (deadlock)."
  [port val]
  (let [done (volatile! false)
        result (volatile! nil)]
    (put! port val (fn [ok]
                     (vreset! result ok)
                     (vreset! done true)))
    (run-until! (fn [] @done) ">!!")
    @result))

;; -- go support ---------------------------------------------------------------

(defn <!
  "Parking take; valid only inside `go`, where the compiler rewrites it. Called
  elsewhere it throws the JVM's assertion message."
  [_port]
  (throw (ex-info "Assert failed: <! used not in (go ...) block\nnil"
                  {:kind :assertion-error})))

(defn >!
  "Parking put; valid only inside `go`, where the compiler rewrites it. Called
  elsewhere it throws the JVM's assertion message."
  [_port _val]
  (throw (ex-info "Assert failed: >! used not in (go ...) block\nnil"
                  {:kind :assertion-error})))

(defn go
  "Placeholder for the `go` macro, which the compiler rewrites; it exists so that
  `:refer [go]` resolves. Calling it as a function throws."
  [& _body]
  (throw (ex-info "go só é suportado como macro reescrita pelo compilador"
                  {:kind :unsupported})))

(defn __go
  "Internal target of `go`: queues `(body k)`, where `k` puts the body's value on
  a new channel of size one and closes it, and returns that channel."
  [body]
  (let [c (chan 1)]
    (dispatch! (fn []
                 (body (fn [v]
                         (when (some? v)
                           (put! c v))
                         (close! c)))))
    c))

(defn __take
  "Internal target of `<!` inside `go`: takes from `port` and continues with `k`
  through the dispatch queue, so long `go` loops do not grow the stack."
  [port k]
  (take! port k false))

(defn __put
  "Internal target of `>!` inside `go`: puts `val` on `port` and continues with `k`
  through the dispatch queue."
  [port val k]
  (put! port val k false))

(defn __bounce
  "Internal target of `recur` in a `go` loop that parks: runs `thunk` through the
  dispatch queue, so each iteration starts on an empty stack."
  [thunk]
  (dispatch! thunk))
