;; resolve and ns-resolve of an unqualified symbol follow the JVM's mappings
;; of the current namespace, and return Vars (#1115): its own definitions,
;; then its refers and renames, then clojure.core without the excluded names;
;; a qualified symbol goes through the namespace's aliases.
(ns app.core
  (:refer-clojure :exclude [filter] :rename {remove core-remove})
  (:require [app.lib :as lib :refer [shout whisper] :rename {whisper quiet}]))

(defn helper [] 1)
(def data {:a 1})

(prn (resolve 'helper) (resolve 'data) (resolve 'app.core/helper))
(prn (resolve 'map) (var? (resolve 'map)) ((resolve 'helper)) @(resolve 'data))
(prn (resolve 'shout) (resolve 'quiet) (resolve 'whisper))
(prn (resolve 'lib/whisper) (resolve 'app.lib/hidden) (resolve 'lib/missing))
(prn (resolve 'filter) (resolve 'core-remove) (resolve 'remove))
(prn (resolve 'nope) (resolve 'nope.ns/x) (resolve 'String))
(prn (ns-resolve 'app.core 'helper) (ns-resolve 'app.lib 'shout) (ns-resolve 'app.lib 'hidden))
(prn (ns-resolve 'app.lib 'helper) (ns-resolve (find-ns 'app.core) 'quiet))
(prn (requiring-resolve 'app.lib/shout) ((requiring-resolve 'app.lib/shout) "hey"))
(prn (= (resolve 'helper) #'helper) (identical? (resolve 'helper) #'helper))
