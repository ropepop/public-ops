.PHONY: test reporter-test deploy-integration-test

reporter-test:
	bash ./scripts/report_test.sh

deploy-integration-test:
	bash ./scripts/deploy_integration_test.sh

test: reporter-test deploy-integration-test
