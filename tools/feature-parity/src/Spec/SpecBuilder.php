<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\FeatureParity\Spec;

use Temporal\FeatureParity\Naming;

final class SpecBuilder
{
    public function build(array $image, ProtoSource $source): array
    {
        $messages = [];
        $enums = [];
        $methods = [];
        foreach ($image['file'] as $file) {
            $prefix = '.' . $file['package'];
            foreach ($file['messageType'] ?? [] as $message) {
                $this->collectMessage($messages, $enums, $source, $prefix, '', $message);
            }
            foreach ($file['enumType'] ?? [] as $enum) {
                $enums[$prefix . '.' . $enum['name']] = $this->entry($source, $prefix, $enum['name'], $enum);
            }
            foreach ($file['service'] ?? [] as $service) {
                if (!\in_array($prefix . '.' . $service['name'], $source->services, true)) {
                    continue;
                }
                foreach ($service['method'] as $method) {
                    if (!self::isDeprecated($method)) {
                        $methods[] = ['service' => $service['name']] + $method;
                    }
                }
            }
        }

        return $this->items($messages, $enums, $methods, $source);
    }

    private function items(array $messages, array $enums, array $methods, ProtoSource $source): array
    {
        $clientRoots = [];
        $workerRoots = [];
        $items = [];
        foreach ($methods as $method) {
            $isWorker = \in_array($method['name'], $source->workerRpcs, true);
            if ($isWorker) {
                \array_push($workerRoots, $method['inputType'], $method['outputType']);
            } else {
                \array_push($clientRoots, $method['inputType'], $method['outputType']);
            }
            $items[] = new Rpc($method['service'], $method['name'], $isWorker);
        }

        $client = $this->reachable($messages, $source, $clientRoots);
        foreach ($this->reachable($messages, $source, \array_merge($clientRoots, $workerRoots)) as $type => $_) {
            $workerOnly = !isset($client[$type]);
            if (isset($messages[$type])) {
                \array_push($items, ...$this->fields($messages[$type], $workerOnly));
            }
            if (isset($enums[$type])) {
                \array_push($items, ...$this->enumValues($enums[$type], $workerOnly));
            }
        }

        $ids = \array_map(static fn(SpecItem $item): string => $item->id, $items);
        $duplicates = \array_keys(\array_filter(\array_count_values($ids), static fn(int $count): bool => $count > 1));
        if ($duplicates !== []) {
            throw new \InvalidArgumentException('Duplicate spec items: ' . \implode(', ', $duplicates));
        }

        return $items;
    }

    private function fields(array $owner, bool $workerOnly): array
    {
        $descriptor = $owner['descriptor'];
        if (($descriptor['options']['mapEntry'] ?? false) || self::isDeprecated($descriptor)) {
            return [];
        }

        $fields = [];
        foreach ($descriptor['field'] ?? [] as $field) {
            if (!self::isDeprecated($field)) {
                $fields[] = new Field($owner['display'], $owner['name'], $field['name'], $field['jsonName'], $workerOnly);
            }
        }

        return $fields;
    }

    private function enumValues(array $owner, bool $workerOnly): array
    {
        $nameParts = \explode('.', $owner['name']);
        $prefix = \strtoupper(Naming::snake(\end($nameParts))) . '_';
        $values = [];
        foreach ($owner['descriptor']['value'] as $value) {
            if (self::isDeprecated($value) || \str_ends_with($value['name'], '_UNSPECIFIED')) {
                continue;
            }
            $short = \str_starts_with($value['name'], $prefix) ? \substr($value['name'], \strlen($prefix)) : $value['name'];
            $values[] = new EnumValue(
                $owner['display'],
                $owner['name'],
                $value['name'],
                [$short, Naming::pascal(\strtolower($short))],
                $workerOnly,
            );
        }

        return $values;
    }

    private function collectMessage(
        array &$messages,
        array &$enums,
        ProtoSource $source,
        string $prefix,
        string $outer,
        array $message,
    ): void {
        $name = $outer === '' ? $message['name'] : $outer . '.' . $message['name'];
        $messages[$prefix . '.' . $name] = $this->entry($source, $prefix, $name, $message);
        foreach ($message['nestedType'] ?? [] as $nested) {
            $this->collectMessage($messages, $enums, $source, $prefix, $name, $nested);
        }
        foreach ($message['enumType'] ?? [] as $enum) {
            $enumName = $name . '.' . $enum['name'];
            $enums[$prefix . '.' . $enumName] = $this->entry($source, $prefix, $enumName, $enum);
        }
    }

    private function entry(ProtoSource $source, string $prefix, string $name, array $descriptor): array
    {
        return [
            'name' => $name,
            'display' => \substr($prefix, \strlen($source->packagePrefix)) . '.' . $name,
            'descriptor' => $descriptor,
        ];
    }

    private function reachable(array $messages, ProtoSource $source, array $roots): array
    {
        $seen = [];
        $queue = $roots;
        while ($queue !== []) {
            $type = \array_pop($queue);
            if (isset($seen[$type]) || !\str_starts_with($type, $source->packagePrefix)) {
                continue;
            }
            $seen[$type] = true;
            foreach ($messages[$type]['descriptor']['field'] ?? [] as $field) {
                if (isset($field['typeName']) && !self::isDeprecated($field)) {
                    $queue[] = $field['typeName'];
                }
            }
        }

        return $seen;
    }

    private static function isDeprecated(array $descriptor): bool
    {
        return ($descriptor['options']['deprecated'] ?? false) === true;
    }
}
