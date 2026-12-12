(ns app.main
  (:require [app.util :as util]))

(prn #app/id {} #app/id [] #app/id false)
(prn #app/inc #app/inc #app/inc 0)
(prn util/base #app/inc util/base)
(prn [#_#app/id 1 2])
