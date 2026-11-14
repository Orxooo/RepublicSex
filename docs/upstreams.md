# 上游与参考项目

- 主上游：[LNPANDY/HGhub-MacOS-iOS-Version](https://github.com/LNPANDY/HGhub-MacOS-iOS-Version)，本地远程名为 `upstream`。
- 播放实现参考：[vps1986/hghub-clone](https://github.com/vps1986/hghub-clone)。这是独立实现，可参考播放接口与故障排查思路，本地远程名为 `reference`。

在本地运行 `git fetch upstream` 或 `git fetch reference` 可以获取各自的更新。新克隆的仓库可以这样添加远程：

```sh
git remote add upstream https://github.com/LNPANDY/HGhub-MacOS-iOS-Version.git
git remote add reference https://github.com/vps1986/hghub-clone.git
```

两个项目的提交历史独立，参考项目的更新需要先检查，再决定是否移植相关改动。
