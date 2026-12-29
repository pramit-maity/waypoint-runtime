const d=document, m=d.getElementById('app'), b=d.getElementById('go'), s=m.firstElementChild, o=m.lastElementChild;
function input(type) {
  const node=d.createElement('input');
  node.type=type;
  m.append(node);
  return node;
}
function watch(target, options) {
  const observer=new MutationObserver(()=>{});
  observer.observe(target,options);
  return observer;
}

