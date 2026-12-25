;; A macro body evaluates static fields of a JDK class, as data.xml's
;; `static-case` does with XMLStreamConstants, and tests map entries with
;; `instance?`, as core.logic's pattern compiler does (#1270).
(ns app.xml
  (:import (javax.xml.stream XMLStreamConstants)
           (clojure.lang MapEntry)))

(defmacro static-case [value & cases]
  `(case ~value
     ~@(mapcat (fn [[field thunk]] [(eval field) thunk]) (partition 2 cases))
     ~@(when (odd? (count cases)) [(last cases)])))

(defmacro entry-kinds [m]
  (list 'quote
        (conj (mapv (fn [e] [(instance? MapEntry e) (instance? clojure.lang.IMapEntry e)
                             (instance? java.util.Map$Entry e) (key e)])
                    (seq m))
              (instance? MapEntry :k))))

(defn kind [code]
  (static-case code
    XMLStreamConstants/START_ELEMENT :start
    XMLStreamConstants/END_ELEMENT :end
    XMLStreamConstants/CHARACTERS :chars
    :other))

(println (map kind [1 2 4 9]) (entry-kinds {:a 1})
         XMLStreamConstants/END_DOCUMENT XMLStreamConstants/ENTITY_DECLARATION)
