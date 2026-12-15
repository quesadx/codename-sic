---
tags: [portfolio]
created: 2026-11-14
---


# Deploy checklist

- [x] Build script produces `dist/`
- [x] Test on a phone
- [ ] Add a 404 page ⏳ 2026-12-21
- [ ] Set up the domain ⏳ 2026-12-23
- [ ] Lighthouse score above 95

```sh
./build.sh && rsync -av dist/ user@host:/var/www/site/
```
