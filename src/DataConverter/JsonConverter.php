<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\DataConverter;

use Doctrine\Common\Annotations\Reader;
use Ramsey\Uuid\Uuid;
use Ramsey\Uuid\UuidInterface;
use Spiral\Attributes\AnnotationReader;
use Spiral\Attributes\AttributeReader;
use Spiral\Attributes\Composite\SelectiveReader;
use Spiral\Attributes\ReaderInterface;
use Temporal\Api\Common\V1\Payload;
use Temporal\Exception\DataConverterException;
use Temporal\Internal\Marshaller\Mapper\AttributeMapperFactory;
use Temporal\Internal\Marshaller\Marshaller;
use Temporal\Internal\Marshaller\MarshallerInterface;
use Temporal\Internal\Support\DateTime;

/**
 * Json converter with the ability to serialize/unserialize DTO objects using JSON.
 */
class JsonConverter extends Converter
{
    /**
     * @var int
     */
    public const JSON_FLAGS = \JSON_THROW_ON_ERROR | \JSON_PRESERVE_ZERO_FRACTION;

    private MarshallerInterface $marshaller;

    public function __construct(?MarshallerInterface $marshaller = null)
    {
        $this->marshaller = $marshaller ?? self::createDefaultMarshaller();
    }

    public function getEncodingType(): string
    {
        return EncodingKeys::METADATA_ENCODING_JSON;
    }

    /**
     * @param mixed $value
     * @throws DataConverterException
     */
    public function toPayload($value): ?Payload
    {
        if (\is_object($value)) {
            $value = match (true) {
                $value instanceof \stdClass => $value,
                $value instanceof UuidInterface => $value->toString(),
                $value instanceof \DateTimeInterface => $value->format(DateTime::RFC3339_MICROSECONDS),
                default => $this->marshaller->marshal($value),
            };
        }

        try {
            return $this->create(\json_encode($value, self::JSON_FLAGS));
        } catch (\Throwable $e) {
            throw new DataConverterException($e->getMessage(), (int) $e->getCode(), $e);
        }
    }

    /**
     * @return mixed|void
     * @throws DataConverterException
     */
    public function fromPayload(Payload $payload, Type $type)
    {
        try {
            $data = \json_decode(
                $payload->getData(),
                $type->getName() === Type::TYPE_ARRAY,
                512,
                self::JSON_FLAGS,
            );
        } catch (\Throwable $e) {
            throw new DataConverterException($e->getMessage(), (int) $e->getCode(), $e);
        }

        if ($data === null && $type->allowsNull()) {
            return null;
        }

        switch ($type->getName()) {
            case Type::TYPE_ANY:
                return $data;

            case Type::TYPE_STRING:
                if (!\is_string($data)) {
                    throw $this->errorInvalidType($type, $data);
                }

                return $data;

            case Type::TYPE_FLOAT:
                if (!\is_float($data)) {
                    throw $this->errorInvalidType($type, $data);
                }

                return $data;

            case Type::TYPE_INT:
                if (!\is_int($data)) {
                    throw $this->errorInvalidType($type, $data);
                }

                return $data;

            case Type::TYPE_BOOL:
                if (!\is_bool($data)) {
                    throw $this->errorInvalidType($type, $data);
                }

                return $data;

            case Type::TYPE_ARRAY:
                if (!\is_array($data)) {
                    throw $this->errorInvalidType($type, $data);
                }

                return $data;

            case UuidInterface::class:
                if (!\is_string($data) || !Uuid::isValid($data)) {
                    throw $this->errorInvalidType($type, $data);
                }

                return Uuid::fromString($data);

            case \DateTimeInterface::class:
            case \DateTimeImmutable::class:
            case \DateTime::class:
                if (!\is_string($data)) {
                    throw $this->errorInvalidType($type, $data);
                }

                return DateTime::parse(
                    $data,
                    class: $type->getName() === \DateTimeInterface::class ? \DateTimeImmutable::class : $type->getName(),
                );

            case Type::TYPE_OBJECT:
                if (!\is_object($data)) {
                    throw $this->errorInvalidType($type, $data);
                }

                return $data;
        }

        if ((\is_object($data) || \is_array($data)) && $type->isClass()) {
            try {
                $reflection = new \ReflectionClass($type->getName());
                if ($reflection->isEnum()) {
                    /**
                     * @var \UnitEnum $data
                     */
                    return $reflection->getConstant($data->name);
                }
            } catch (\ReflectionException $e) {
                throw new DataConverterException($e->getMessage(), $e->getCode(), $e);
            }

            if ($type->isArrayOf()) {
                $result = [];
                foreach ($data as $key => $value) {
                    $result[$key] = $this->unmarshal($value, $reflection);
                }

                return $result;
            }

            return $this->unmarshal($data, $reflection);
        }

        throw $this->errorInvalidTypeName($type);
    }

    private static function createDefaultMarshaller(): MarshallerInterface
    {
        return new Marshaller(new AttributeMapperFactory(self::createDefaultReader()));
    }

    private static function createDefaultReader(): ReaderInterface
    {
        if (\interface_exists(Reader::class)) {
            return new SelectiveReader([new AnnotationReader(), new AttributeReader()]);
        }

        return new AttributeReader();
    }

    /**
     * @param object|array $context
     */
    private function toHashMap($context): array
    {
        if (\is_object($context)) {
            $context = (array) $context;
        }

        foreach ($context as $key => $value) {
            if (\is_object($value) || \is_array($value)) {
                $context[$key] = $this->toHashMap($value);
            }
        }

        return $context;
    }

    private function errorInvalidTypeName(Type $type): DataConverterException
    {
        $message = \vsprintf('Type named "%s" is not a valid type name', [
            $type->getName(),
        ]);

        return new DataConverterException($message);
    }

    /**
     * @param mixed $data
     */
    private function errorInvalidType(Type $type, $data): DataConverterException
    {
        $message = \vsprintf('The passed value of type "%s" can not be converted to required type "%s"', [
            \get_debug_type($data),
            $type->getName(),
        ]);

        return new DataConverterException($message);
    }

    /**
     * @template T of object
     *
     * @param \ReflectionClass<T> $reflection
     *
     * @return T
     */
    private function unmarshal(object|array $data, \ReflectionClass $reflection): object
    {
        return $this->marshaller->unmarshal(
            $this->toHashMap($data),
            $reflection->newInstanceWithoutConstructor(),
        );
    }
}
