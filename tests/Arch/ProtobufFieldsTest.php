<?php

declare(strict_types=1);

namespace Temporal\Tests\Arch;

use Google\Protobuf\DescriptorPool;
use Google\Protobuf\FieldDescriptor;
use Google\Protobuf\Internal\Message;
use PHPUnit\Framework\TestCase;
use Temporal\Internal\Marshaller\Meta\Marshal;

final class ProtobufFieldsTest extends TestCase
{
    private const BASELINE = __DIR__ . '/protobuf-fields-baseline.txt';

    public function testDtosHaveAllProtobufFields(): void
    {
        $actual = [];
        foreach (self::dtos() as $dto => $message) {
            $actual[] = \rtrim($dto . ': ' . \implode(', ', self::missingFields(new \ReflectionClass($dto), $message)));
        }
        \sort($actual);

        if (!\is_file(self::BASELINE)) {
            \file_put_contents(self::BASELINE, \implode("\n", $actual) . "\n");
            self::fail('The baseline is created. Review it and run the test again.');
        }

        self::assertSame(
            \file(self::BASELINE, \FILE_IGNORE_NEW_LINES),
            $actual,
            'The SDK does not have all the protobuf fields. Add the fields to the DTO, or delete the baseline and run the test to accept the difference.',
        );
    }

    private static function dtos(): iterable
    {
        $src = \dirname(__DIR__, 2) . '/src/';
        foreach (new \RecursiveIteratorIterator(new \RecursiveDirectoryIterator($src, \FilesystemIterator::SKIP_DOTS)) as $file) {
            if (!\str_contains(\file_get_contents($file->getPathname()), '@see \Temporal\Api\\')) {
                continue;
            }
            $dto = 'Temporal\\' . \strtr(\substr($file->getPathname(), \strlen($src), -4), '/', '\\');
            $doc = (string) (new \ReflectionClass($dto))->getDocComment();
            if (\preg_match('/@see \\\\(Temporal\\\\Api\\\\[\w\\\\]+)/', $doc, $match) && \is_subclass_of($match[1], Message::class)) {
                yield $dto => $match[1];
            }
        }
    }

    private static function missingFields(\ReflectionClass $dto, string $message): array
    {
        $_ = new $message();
        $descriptor = DescriptorPool::getGeneratedPool()->getDescriptorByClassName($message);
        $names = self::propertyNames($dto);

        $missing = [];
        for ($i = 0; $i < $descriptor->getFieldCount(); ++$i) {
            $field = $descriptor->getField($i);
            $camelCase = \lcfirst(\str_replace('_', '', \ucwords($field->getName(), '_')));
            $isDeprecated = \str_contains((string) (new \ReflectionMethod($message, "get$camelCase"))->getDocComment(), '@deprecated');
            if (!$isDeprecated && !\in_array($camelCase, $names, true) && !self::hasFactory($dto, $field, $camelCase)) {
                $missing[] = $field->getName();
            }
        }

        return $missing;
    }

    private static function propertyNames(\ReflectionClass $dto): array
    {
        $names = [];
        foreach ($dto->getProperties() as $property) {
            $attributes = $property->getAttributes(Marshal::class, \ReflectionAttribute::IS_INSTANCEOF);
            foreach ($attributes as $attribute) {
                $names[] = \lcfirst(\str_replace('_', '', \ucwords($attribute->newInstance()->name ?? $property->name, '_')));
            }
            if ($attributes === []) {
                $names[] = $property->name;
            }
        }

        return $names;
    }

    private static function hasFactory(\ReflectionClass $dto, FieldDescriptor $field, string $name): bool
    {
        return $field->getContainingOneof() !== null
            && $dto->hasMethod($name)
            && $dto->getMethod($name)->isPublic()
            && $dto->getMethod($name)->isStatic();
    }
}
