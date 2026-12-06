(ns e.java-interop.slf4j-logger-mdc
  (:import (org.slf4j Logger LoggerFactory MDC)
           (org.slf4j.spi MDCAdapter)))

;; Shapes from io.pedestal.log: the LoggerSource and LoggingMDC protocols
;; extended to the slf4j Logger and MDCAdapter, and its logging macros.

(defprotocol LoggerSource
  (-level-enabled? [t level-key])
  (-debug [t body])
  (-info [t body])
  (-warn [t body])
  (-error [t body]))

(extend-protocol LoggerSource
  Logger
  (-level-enabled? [t level-key]
    (case level-key
      :trace (.isTraceEnabled t)
      :debug (.isDebugEnabled t)
      :info (.isInfoEnabled t)
      :warn (.isWarnEnabled t)
      :error (.isErrorEnabled t)))
  (-debug [t body] (.debug t ^String body))
  (-info [t body] (.info t ^String body))
  (-warn [t body] (.warn t ^String body))
  (-error [t body] (.error t ^String body)))

(defprotocol LoggingMDC
  (-get-mdc [t k] [t k not-found])
  (-put-mdc [t k v])
  (-remove-mdc [t k])
  (-clear-mdc [t]))

(extend-protocol LoggingMDC
  MDCAdapter
  (-get-mdc
    ([t k]
     (when k
       (.get t ^String (str k))))
    ([t k not-found]
     (when k
       (or (.get t ^String (str k))
           not-found))))
  (-put-mdc [t k v]
    (when k
      (.put t ^String (str k) ^String (str v)))
    t)
  (-remove-mdc [t k]
    (when k
      (.remove t ^String (str k)))
    t)
  (-clear-mdc [t]
    (.clear t)
    t))

(defmacro info [logger event]
  `(let [logger# ~logger]
     (when (-level-enabled? logger# :info)
       (-info logger# (pr-str ~event)))))

(def logger (LoggerFactory/getLogger "e.java-interop.slf4j-logger-mdc"))

(def mdc (MDC/getMDCAdapter))

(println (map #(-level-enabled? logger %) [:trace :debug :info :warn :error]))
(println (info logger {:event :started :port 8080}) (-debug logger "hidden"))
(-warn logger "careful")
(-error logger "failed")
(-> mdc (-put-mdc :request-id 42) (-put-mdc nil 1) (-put-mdc "user" :ana))
(println (-get-mdc mdc :request-id) (-get-mdc mdc "user") (-get-mdc mdc :missing :none)
         (-get-mdc mdc nil) (-get-mdc mdc nil :none))
(-remove-mdc mdc :request-id)
(println (-get-mdc mdc :request-id :gone) (-get-mdc mdc "user"))
(-clear-mdc mdc)
(println (-get-mdc mdc "user") (identical? mdc (MDC/getMDCAdapter)))
(println (instance? Logger logger) (.getName logger)
         (identical? logger (LoggerFactory/getLogger "e.java-interop.slf4j-logger-mdc")))

;; io.pedestal.log/maybe-init-java-util-log: the jul-to-slf4j bridge is absent.
(defn maybe-init-java-util-log
  []
  (when-let [bridge (try (.. Thread currentThread getContextClassLoader
                             (loadClass "org.slf4j.bridge.SLF4JBridgeHandler"))
                         (catch Throwable _
                           nil))]
    (.. ^Class bridge
        (getMethod "removeHandlersForRootLogger" (make-array Class 0))
        (invoke nil (make-array Object 0)))
    (.. ^Class bridge
        (getMethod "install" (make-array Class 0))
        (invoke nil (make-array Object 0)))))

(println (maybe-init-java-util-log)
         (try (.loadClass (.getContextClassLoader (Thread/currentThread)) "x.Y")
              (catch ClassNotFoundException e [(.getMessage e) (instance? Exception e)])))
