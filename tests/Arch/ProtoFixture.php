<?php

declare(strict_types=1);

namespace Temporal\Tests\Arch;

use Google\Protobuf\DescriptorPool;
use Google\Protobuf\FieldDescriptor;
use Google\Protobuf\Internal\GPBType;
use Google\Protobuf\Internal\Message;
use Temporal\Api\Common\V1\Payload;
use Temporal\Api\Sdk\V1\UserMetadata;
use Temporal\DataConverter\DataConverter;

final class ProtoFixture
{
    private function __construct(private readonly string $class, private readonly array $fields) {}

    public static function generate(Message $message, array $parents = []): iterable
    {
        $class = $message::class;
        if ((\array_count_values($parents)[$class] ?? 0) >= 2) {
            return;
        }
        $parents[] = $class;
        $descriptor = DescriptorPool::getGeneratedPool()->getDescriptorByClassName($class);
        $groups = [];
        for ($i = 0; $i < $descriptor->getFieldCount(); ++$i) {
            $field = $descriptor->getField($i);
            $group = $field->getContainingOneof()?->getName() ?? $i;
            foreach (self::values($field, $parents) as $variant => $value) {
                $path = $field->getName() . ($variant ? '.' . $variant : '');
                $groups[$group][$path] = [$field->getName() => $value];
            }
        }

        $base = \array_map(static fn(array $choices) => \reset($choices), $groups);
        yield '' => new self($class, \array_merge(...\array_values($base)));
        foreach ($groups as $group => $choices) {
            foreach (\array_slice($choices, 1, null, true) as $path => $choice) {
                $row = [$group => $choice] + $base;
                yield $path => new self($class, \array_merge(...\array_values($row)));
            }
        }
    }

    private static function values(FieldDescriptor $field, array $parents): iterable
    {
        if ($field->isMap()) {
            $entry = $field->getMessageType();
            $key = $entry->getField(0)->getType() === GPBType::STRING ? 'key' : 1;
            foreach (self::values($entry->getField(1), $parents) as $variant => $value) {
                yield $variant => [$key => $value];
            }

            return;
        }

        $values = match ($field->getType()) {
            GPBType::MESSAGE => self::nestedValues($field, $parents),
            GPBType::ENUM => [$field->getEnumType()->getValue($field->getEnumType()->getValueCount() - 1)->getNumber()],
            GPBType::STRING, GPBType::BYTES => [$field->getName()],
            GPBType::BOOL => [true],
            default => [$field->getName() === 'nanos' ? 500_000_000 : 1],
        };

        foreach ($values as $variant => $value) {
            yield $variant => $field->isRepeated() ? [$value] : $value;
        }
    }

    private static function nestedValues(FieldDescriptor $field, array $parents): iterable
    {
        $class = $field->getMessageType()->getClass();
        if (\end($parents) === UserMetadata::class && $class === Payload::class) {
            return [DataConverter::createDefault()->toPayload($field->getName())];
        }

        return self::generate(new $class(), $parents);
    }

    public function message(): Message
    {
        return new $this->class(self::build($this->fields));
    }

    private static function build(mixed $value): mixed
    {
        return match (true) {
            $value instanceof self => $value->message(),
            \is_array($value) => \array_map(self::build(...), $value),
            default => $value,
        };
    }

    public function withoutLeaves(): iterable
    {
        foreach ($this->fields as $name => $value) {
            $child = \is_array($value) ? \reset($value) : $value;
            $fields = $this->fields;
            if ($child instanceof self && $child->fields !== []) {
                foreach ($child->withoutLeaves() as $path => $replacement) {
                    $fields[$name] = \is_array($value) ? [\array_key_first($value) => $replacement] : $replacement;
                    yield $name . '.' . $path => new self($this->class, $fields);
                }
            } else {
                unset($fields[$name]);
                yield $name => new self($this->class, $fields);
            }
        }
    }

    public static function report(string $class, array $ignored, array $allowed): string
    {
        $name = DescriptorPool::getGeneratedPool()->getDescriptorByClassName($class)->getFullName();
        $lines = [];
        $missing = \array_diff_key($ignored, $allowed);
        $unused = \array_diff_key($allowed, $ignored);
        if ($missing !== []) {
            $lines[] = "The PHP SDK does not support these protobuf fields in $name";
            \ksort($missing);
            $lines = [...$lines, ...\array_keys($missing)];
        }
        if ($unused !== []) {
            $lines[] = "Remove unused exceptions for $name";
            $lines = [...$lines, ...\array_keys($unused)];
        }

        return \implode("\n", $lines);
    }
}
