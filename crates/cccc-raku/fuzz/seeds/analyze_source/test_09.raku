sub f {\n  try {\n    die 'x';\n    CATCH {\n      when X::AdHoc { 1 }\n      default { 2 }\n    }\n  }\n}
