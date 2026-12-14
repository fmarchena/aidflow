# Building with the AWS Amplify skill

See [installation receipt](agent-toolkit.txt) for the time, upstream Git revision and SHA-256 of the installed skill. The toolkit was installed locally from [AWS Agent Toolkit](https://github.com/aws/agent-toolkit-for-aws) by checking out the official plugin and copying its aws-amplify skill directory with all references into the project skill directory. The installed files are intentionally excluded from version control.

To reproduce on a new checkout with an empty project skills directory, run from the repository root.

```sh
scratch=$(mktemp -d)
git clone --filter=blob:none --sparse https://github.com/aws/agent-toolkit-for-aws.git "$scratch/toolkit"
git -C "$scratch/toolkit" sparse-checkout set plugins/aws-core/skills/aws-amplify
git -C "$scratch/toolkit" checkout 3d2612997c6e4d2741f9d9c01f26d24590cbd8aa
mkdir -p .agents/skills
cp -R "$scratch/toolkit/plugins/aws-core/skills/aws-amplify" .agents/skills/
shasum -a 256 .agents/skills/aws-amplify/SKILL.md
```

The agent used SKILL.md, getting-started.md, core-app.md, core-routes.md and deployment-deploy.md while building AidFlow. The project started without Amplify configuration. The skill informed the decision to use Gen 3, a dedicated static web root, Node 24, a locked npm install, a local type check and production build, and spa_fallback so static assets keep their own URLs. The frontend uses the public API origin. Database credentials and runtime keys stay in Kubernetes. See [the actual build configuration](../web/amplify.jsonc).

From web/ with a current AWS CLI v2, verify account, region and Basic plan first. Confirm there is no unrelated app with this name before the first deployment. The default preview deployment prints the actual Visit and Monitor URLs.

```sh
aws amplifygen3 app list
aws amplifygen3 app get --app aidflow-community
npm ci
npm run build
aws amplifygen3 deploy
```

On the first deployment the expected app lookup is a missing app, not an authentication or authorization failure. Do not continue if the account, pricing plan or app ownership is uncertain. Verify public access using a fresh browser session after the service finishes deploying.
