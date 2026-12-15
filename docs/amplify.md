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

## Local packaging

Three public catalogs are shared with the Rust API. Uploading the web directory alone would lose those imports. From a clean Git checkout and Node 24, run the following with a new path outside the repository. The packaging tool selects versioned web sources, adds the three JSON catalogs, and updates their imports in the staging copy. It skips credentials, the backend and local environment files.

```sh
python3 -B tools/stage_amplify.py "$STAGING_DIR"
(cd "$STAGING_DIR" && npm ci && npm run build)
python3 -B tools/web_budget.py "$STAGING_DIR/dist"
```

The budget covers JavaScript and CSS for the initial Field sign-in page, including module preloads. The 50 KiB gzip threshold excludes the fonts, icons served as files, later sections and API responses. The single-file portable build intentionally loads all views and uses a separate build mode.

## Later AWS step

From the staging directory with a current AWS CLI v2, verify account, region and eligibility for the free tier first. Confirm there is no unrelated app with this name before the first deployment. The default preview deployment prints the actual Visit and Monitor URLs.

```sh
aws amplifygen3 app list
aws amplifygen3 app get --app aidflow-community
aws amplifygen3 deploy
```

On the first deployment the expected app lookup is a missing app, not an authentication or authorization failure. Do not continue if the account, pricing plan or app ownership is uncertain. Verify public access using a fresh browser session after the service finishes deploying.

## Competition checklist

Review the [official terms](https://builder.aws.com/build/hackathons/f6996585-e410-3e91-911c-cffaf779e7ae/amplify-your-ideas?tab=rules) and [competition overview](https://builder.aws.com/build/hackathons/f6996585-e410-3e91-911c-cffaf779e7ae/amplify-your-ideas) again before submission.

- Submit before January 15, 2027 at 11:59 p.m. Pacific time, January 16 at 2:59 a.m. in Panama. Check personal eligibility and rights to the materials. Document when development and testing began. Clarify the originality and prior-publication condition with the organizers given the existing public pilot.
- Use **Social Good** and `#social-good`. Keep the GitHub repository public with its README and MIT license. Retain the skill installation evidence and a record of the actual build decisions.
- Deploy the frontend on the Amplify free tier and verify that humans and the automated evaluator can run the public simulation without signing in. Test the API from the final URL and keep both online through judging, January 16 to February 12 Pacific time, and any finalist revisions. Keep private operations authenticated.
- Publish at least 500 words on AWS Builder Center. Include the problem, design, key discovery, tip for other builders, lessons and future changes, actual costs and category. Link to the live app, repository and video.
- Use an original public demo on YouTube, Vimeo, Facebook Video or Youku. Keep it under three minutes. Mention the AWS Amplify your Ideas Competition aloud and start the description with `#AWSAmplifyCompetition`. Use cleared media and fictional operations only.
- Innovation, execution, impact and storytelling each account for a quarter of the score. Show a measurable comparison between two drills. Clearly distinguish simulated improvements from verified field outcomes.
