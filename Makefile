# default target
default: echo

echo:
	@echo "Hello world!"

generate-client:
	php resources/scripts/generate-client.php
