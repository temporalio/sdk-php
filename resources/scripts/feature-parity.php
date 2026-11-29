<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

const SERVICES = [
    '.temporal.api.workflowservice.v1.WorkflowService',
    '.temporal.api.operatorservice.v1.OperatorService',
];

const WORKER_RPCS = [
    'PollWorkflowTaskQueue',
    'RespondWorkflowTaskCompleted',
    'RespondWorkflowTaskFailed',
    'PollActivityTaskQueue',
    'RespondQueryTaskCompleted',
    'ResetStickyTaskQueue',
    'ShutdownWorker',
    'PollNexusTaskQueue',
    'RespondNexusTaskCompleted',
    'RespondNexusTaskFailed',
    'RecordWorkerHeartbeat',
];

const SDKS = [
    'php' => [
        'roots' => ['src'],
        'extensions' => ['php'],
        'exclude' => ['#^src/Client/GRPC/(ServiceClient|OperatorClient|CloudClient)(Interface)?\.php$#'],
        'functionStart' => '\bfunction\b',
        'engine' => true,
    ],
    'go' => [
        'roots' => ['.'],
        'extensions' => ['go'],
        'exclude' => ['#_test\.go$#', '#^(mocks|test|contrib|internal/cmd)/#'],
        'functionStart' => '^func\s',
        'engine' => false,
    ],
    'java' => [
        'roots' => ['temporal-sdk/src/main', 'temporal-serviceclient/src/main/java', 'temporal-testing/src/main'],
        'extensions' => ['java', 'kt'],
        'exclude' => [],
        'functionStart' => '^\s*(?:(?:public|protected|private|static|final|synchronized|abstract|default)\s+)+[\w<>\[\], ?.]+\s+\w+\s*\(|\bfun\s+\w+',
        'engine' => false,
    ],
    'python' => [
        'roots' => ['temporalio'],
        'extensions' => ['py'],
        'exclude' => [
            '#^temporalio/(api|contrib)/#',
            '#^temporalio/bridge/(proto|sdk-core)/#',
            '#^temporalio/bridge/services_generated\.py$#',
        ],
        'functionStart' => '^\s*(?:async\s+)?def\s',
        'engine' => true,
    ],
    'typescript' => [
        'roots' => ['packages'],
        'extensions' => ['ts'],
        'exclude' => [
            '#/(node_modules|lib)/#',
            '#^packages/(proto|core-bridge/sdk-core|test|test-helpers|docs|create-project|nyc-test-coverage)/#',
            '#\.d\.ts$#',
        ],
        'functionStart' => '\bfunction\b|^\s*(?:(?:public|private|protected|static|async)\s+)+[\w$]+\s*[<(]|^\s*(?:export\s+)?const\s+[\w$]+\s*=\s*(?:async\s*)?\(',
        'engine' => true,
    ],
];

function pascal(string $snake): string
{
    return \str_replace('_', '', \ucwords($snake, '_'));
}

function snake(string $pascal): string
{
    return \strtolower(\preg_replace('/(?<!^)[A-Z]/', '_$0', $pascal));
}

function isDeprecated(array $descriptor): bool
{
    return ($descriptor['options']['deprecated'] ?? false) === true;
}

function loadSpec(string $apiDir): array
{
    $command = 'buf build ' . \escapeshellarg($apiDir) . ' --exclude-source-info -o -#format=json';
    \exec($command, $output, $exitCode);
    if ($exitCode !== 0) {
        throw new RuntimeException("Command failed: $command");
    }

    $spec = ['messages' => [], 'enums' => [], 'methods' => []];
    foreach (\json_decode(\implode("\n", $output), true, flags: JSON_THROW_ON_ERROR)['file'] as $file) {
        $prefix = '.' . $file['package'];
        foreach ($file['messageType'] ?? [] as $message) {
            collectMessage($spec, $prefix, '', $message);
        }
        foreach ($file['enumType'] ?? [] as $enum) {
            $spec['enums'][$prefix . '.' . $enum['name']] = ['name' => $enum['name'], 'display' => display($prefix, $enum['name']), 'enum' => $enum];
        }
        foreach ($file['service'] ?? [] as $service) {
            if (!\in_array($prefix . '.' . $service['name'], SERVICES, true)) {
                continue;
            }
            foreach ($service['method'] as $method) {
                if (!isDeprecated($method)) {
                    $spec['methods'][] = ['service' => $service['name']] + $method;
                }
            }
        }
    }

    return $spec;
}

function collectMessage(array &$spec, string $prefix, string $outer, array $message): void
{
    $name = $outer === '' ? $message['name'] : $outer . '.' . $message['name'];
    $spec['messages'][$prefix . '.' . $name] = ['name' => $name, 'display' => display($prefix, $name), 'message' => $message];
    foreach ($message['nestedType'] ?? [] as $nested) {
        collectMessage($spec, $prefix, $name, $nested);
    }
    foreach ($message['enumType'] ?? [] as $enum) {
        $enumName = $name . '.' . $enum['name'];
        $spec['enums'][$prefix . '.' . $enumName] = ['name' => $enumName, 'display' => display($prefix, $enumName), 'enum' => $enum];
    }
}

function display(string $packagePrefix, string $name): string
{
    return \substr($packagePrefix, \strlen('.temporal.api.')) . '.' . $name;
}

function reachable(array $spec, array $roots): array
{
    $seen = [];
    $queue = $roots;
    while ($queue !== []) {
        $type = \array_pop($queue);
        if (isset($seen[$type]) || !\str_starts_with($type, '.temporal.api.')) {
            continue;
        }
        $seen[$type] = true;
        foreach ($spec['messages'][$type]['message']['field'] ?? [] as $field) {
            if (isset($field['typeName']) && !isDeprecated($field)) {
                $queue[] = $field['typeName'];
            }
        }
    }

    return $seen;
}

function typeTokens(string $name, string $lang): array
{
    $parts = \explode('.', $name);
    $tokens = [\end($parts), \implode('_', $parts)];
    if ($lang === 'typescript') {
        $tokens[] = 'I' . \end($parts);
    }

    return \array_unique($tokens);
}

function accessorTokens(array $field, string $lang): array
{
    $pascal = pascal($field['name']);

    return match ($lang) {
        'php' => ["set$pascal", "get$pascal", "has$pascal", "clear$pascal"],
        'go' => [$pascal, "Get$pascal"],
        'java' => [
            "set$pascal", "get$pascal", "has$pascal", "clear$pascal", "add$pascal", "addAll$pascal",
            "put$pascal", "putAll$pascal", "get{$pascal}List", "get{$pascal}Count", "get{$pascal}Map",
            "get{$pascal}OrBuilder", "get{$pascal}Value", "set{$pascal}Value",
        ],
        'python' => [$field['name']],
        'typescript' => [$field['jsonName']],
    };
}

function methodToken(string $method, string $lang): string
{
    return match ($lang) {
        'php', 'go' => $method,
        'java', 'typescript' => \lcfirst($method),
        'python' => snake($method),
    };
}

function buildItems(array $spec): array
{
    $clientRoots = [];
    $workerRoots = [];
    $items = [];
    foreach ($spec['methods'] as $method) {
        $isWorker = \in_array($method['name'], WORKER_RPCS, true);
        if ($isWorker) {
            \array_push($workerRoots, $method['inputType'], $method['outputType']);
        } else {
            \array_push($clientRoots, $method['inputType'], $method['outputType']);
        }
        $items[] = [
            'kind' => 'rpc',
            'id' => $method['service'] . '.' . $method['name'],
            'method' => $method['name'],
            'group' => null,
            'workerOnly' => $isWorker,
        ];
    }

    $client = reachable($spec, $clientRoots);
    foreach (reachable($spec, \array_merge($clientRoots, $workerRoots)) as $type => $_) {
        if (isset($spec['messages'][$type])) {
            $owner = $spec['messages'][$type];
            if (($owner['message']['options']['mapEntry'] ?? false) || isDeprecated($owner['message'])) {
                continue;
            }
            foreach ($owner['message']['field'] ?? [] as $field) {
                if (!isDeprecated($field)) {
                    $items[] = [
                        'kind' => 'field',
                        'id' => $owner['display'] . '.' . $field['name'],
                        'owner' => $owner['name'],
                        'group' => $owner['display'],
                        'field' => $field,
                        'workerOnly' => !isset($client[$type]),
                    ];
                }
            }
        }
        if (isset($spec['enums'][$type])) {
            $owner = $spec['enums'][$type];
            $nameParts = \explode('.', $owner['name']);
            $prefix = \strtoupper(snake(\end($nameParts))) . '_';
            foreach ($owner['enum']['value'] as $value) {
                if (isDeprecated($value) || \str_ends_with($value['name'], '_UNSPECIFIED')) {
                    continue;
                }
                $short = \str_starts_with($value['name'], $prefix) ? \substr($value['name'], \strlen($prefix)) : $value['name'];
                $items[] = [
                    'kind' => 'enum',
                    'id' => $owner['display'] . '.' . $value['name'],
                    'owner' => $owner['name'],
                    'group' => $owner['display'],
                    'value' => $value['name'],
                    'short' => [$short, pascal(\strtolower($short))],
                    'workerOnly' => !isset($client[$type]),
                ];
            }
        }
    }

    return $items;
}

function indexSdk(string $dir, array $profile): array
{
    $index = [];
    $chunkId = 0;
    foreach ($profile['roots'] as $root) {
        $iterator = new RecursiveIteratorIterator(new RecursiveDirectoryIterator("$dir/$root", FilesystemIterator::SKIP_DOTS));
        foreach ($iterator as $file) {
            $relative = \ltrim(\substr($file->getPathname(), \strlen($dir)), '/');
            $relative = \str_starts_with($relative, './') ? \substr($relative, 2) : $relative;
            if (!\in_array($file->getExtension(), $profile['extensions'], true) || matchesAny($relative, $profile['exclude'])) {
                continue;
            }
            $functions = \preg_split('/(?=' . $profile['functionStart'] . ')/m', \file_get_contents($file->getPathname()));
            foreach ($functions as $function) {
                \preg_match_all('/[A-Za-z_][A-Za-z0-9_]*/', $function, $matches);
                ++$chunkId;
                foreach (\array_unique($matches[0]) as $token) {
                    $index[$token][$chunkId] = true;
                }
            }
        }
    }

    return $index;
}

function matchesAny(string $path, array $patterns): bool
{
    foreach ($patterns as $pattern) {
        if (\preg_match($pattern, $path) === 1) {
            return true;
        }
    }

    return false;
}

function filesOf(array $index, array $tokens): array
{
    $files = [];
    foreach ($tokens as $token) {
        $files += $index[$token] ?? [];
    }

    return $files;
}

function status(array $item, string $lang, array $index, bool $engine): string
{
    $status = match ($item['kind']) {
        'rpc' => filesOf($index, [methodToken($item['method'], $lang)]) === [] ? 'missing' : 'covered',
        'field' => fieldStatus($item, $lang, $index),
        'enum' => enumStatus($item, $lang, $index),
    };

    if ($status !== 'covered' && $engine && $item['workerOnly']) {
        return 'engine';
    }

    return $status;
}

function fieldStatus(array $item, string $lang, array $index): string
{
    $accessorFiles = filesOf($index, accessorTokens($item['field'], $lang));
    if ($accessorFiles === []) {
        return 'missing';
    }
    if (\array_intersect_key($accessorFiles, filesOf($index, typeTokens($item['owner'], $lang))) === []) {
        return 'weak';
    }

    return 'covered';
}

function enumStatus(array $item, string $lang, array $index): string
{
    if (filesOf($index, [$item['value']]) !== []) {
        return 'covered';
    }
    if (\array_intersect_key(filesOf($index, $item['short']), filesOf($index, typeTokens($item['owner'], $lang))) !== []) {
        return 'covered';
    }

    return 'missing';
}

function gitHead(string $dir): string
{
    return \trim((string) \shell_exec('git -C ' . \escapeshellarg($dir) . ' log -1 --format="%h %cs" 2>/dev/null'));
}

function render(array $items, array $statuses, array $dirs, string $apiDir): string
{
    $langs = \array_keys($dirs);
    $out = "# Feature parity against temporalio/api\n\n";
    $out .= '- spec: `' . gitHead($apiDir) . "`\n";
    foreach ($dirs as $lang => $dir) {
        $out .= "- $lang: `" . gitHead($dir) . "`\n";
    }
    $out .= "\nCell: covered/scored, `~` weak (accessor found, owner type not in the same function), "
        . "`engine` worker-side items that the core or RoadRunner engine handles (not scored).\n\n";
    $out .= '| kind | ' . \implode(' | ', $langs) . " |\n|---|" . \str_repeat('---|', \count($langs)) . "\n";
    foreach (['rpc', 'field', 'enum'] as $kind) {
        $row = [];
        foreach ($langs as $lang) {
            $counts = ['covered' => 0, 'weak' => 0, 'missing' => 0, 'engine' => 0];
            foreach ($items as $i => $item) {
                if ($item['kind'] === $kind) {
                    ++$counts[$statuses[$lang][$i]];
                }
            }
            $scored = $counts['covered'] + $counts['weak'] + $counts['missing'];
            $row[] = "{$counts['covered']}/$scored ~{$counts['weak']} engine {$counts['engine']}";
        }
        $out .= "| $kind | " . \implode(' | ', $row) . " |\n";
    }

    foreach ($langs as $lang) {
        $groups = [];
        foreach ($items as $i => $item) {
            if ($statuses[$lang][$i] === 'engine') {
                continue;
            }
            $group = &$groups[$item['kind']][$item['group'] ?? $item['id']];
            $group['scored'] = ($group['scored'] ?? 0) + 1;
            $group['covered'] = ($group['covered'] ?? 0) + ($statuses[$lang][$i] === 'covered' ? 1 : 0);
            if ($statuses[$lang][$i] !== 'covered') {
                $group['weak'][$item['id']] = $statuses[$lang][$i] === 'weak';
                $group['gaps'][$item['id']] = \array_filter(
                    $langs,
                    static fn(string $other): bool => $statuses[$other][$i] === 'covered',
                );
            }
            unset($group);
        }
        $out .= "\n## Gaps in $lang\n\nSpec items that $lang does not use (`~` weak), when another SDK uses them "
            . "or when $lang uses other members of the same message or enum.\n";
        foreach ($groups as $kind => $kindGroups) {
            $lines = ['used by another SDK' => [], 'used by no SDK' => []];
            foreach ($kindGroups as $name => $group) {
                if (!isset($group['gaps'])) {
                    continue;
                }
                if ($group['covered'] === 0) {
                    $others = \array_unique(\array_merge(...\array_values($group['gaps'])));
                    if ($others !== [] && $group['scored'] === 1) {
                        $lines['used by another SDK'][] = '- `' . \array_key_first($group['gaps']) . '`: ' . \implode(', ', $others);
                    } elseif ($others !== []) {
                        $lines['used by another SDK'][] = "- `$name` (all {$group['scored']} unused): " . \implode(', ', $others);
                    }
                    continue;
                }
                foreach ($group['gaps'] as $id => $others) {
                    $weak = $group['weak'][$id] ? ' ~' : '';
                    if ($others === []) {
                        $lines['used by no SDK'][] = "- `$id`$weak";
                    } else {
                        $lines['used by another SDK'][] = "- `$id`$weak: " . \implode(', ', $others);
                    }
                }
            }
            foreach ($lines as $title => $section) {
                if ($section !== []) {
                    $out .= "\n### $kind, $title (" . \count($section) . ")\n\n" . \implode("\n", $section) . "\n";
                }
            }
        }
    }

    return $out;
}

$apiDir = null;
$dirs = [];
foreach (\array_slice($argv, 1) as $argument) {
    if (\str_starts_with($argument, '--api=')) {
        $apiDir = \rtrim(\substr($argument, 6), '/');
        continue;
    }
    [$lang, $dir] = \explode('=', $argument, 2) + [1 => null];
    if (!isset(SDKS[$lang]) || $dir === null) {
        \fwrite(STDERR, "Usage: php feature-parity.php --api=<temporalio/api dir> <lang>=<sdk dir>...\n"
            . 'Languages: ' . \implode(', ', \array_keys(SDKS)) . "\n");
        exit(1);
    }
    $dirs[$lang] = \rtrim($dir, '/');
}
if ($apiDir === null || $dirs === []) {
    \fwrite(STDERR, "Usage: php feature-parity.php --api=<temporalio/api dir> <lang>=<sdk dir>...\n");
    exit(1);
}

$items = buildItems(loadSpec($apiDir));
$statuses = [];
foreach ($dirs as $lang => $dir) {
    $index = indexSdk($dir, SDKS[$lang]);
    foreach ($items as $i => $item) {
        $statuses[$lang][$i] = status($item, $lang, $index, SDKS[$lang]['engine']);
    }
}

echo render($items, $statuses, $dirs, $apiDir);
