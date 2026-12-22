(let [forms (quote [& . case* catch def deftype* do finally fn* if let* letfn* loop* monitor-enter monitor-exit new quote recur reify* set! throw try var clojure.core/import*])]
  (prn (every? special-symbol? forms))
  (prn (mapv special-symbol? '[if clojure.core/if . java.lang.String. let let* fn fn*]))
  (prn (mapv special-symbol? [:if "if" nil 0 'ns/try 'when 'import])))
