<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Internal\Marshaller\Type;

use Carbon\CarbonInterval;
use Google\Protobuf\Duration;
use Temporal\Internal\Marshaller\MarshallerInterface;
use Temporal\Internal\Marshaller\MarshallingRule;
use Temporal\Internal\Support\DateInterval;
use Temporal\Internal\Support\Inheritance;

/**
 * @psalm-import-type DateIntervalFormat from DateInterval
 * @psalm-import-type DateIntervalValue from DateInterval
 * @extends Type<int|Duration, DateIntervalValue>
 */
class DurationJsonType extends Type implements DetectableTypeInterface, RuleFactoryInterface
{
    /**
     * @var DateIntervalFormat
     */
    private string $fallbackFormat;

    /**
     * @param DateIntervalFormat $format Fall back format for parsing when the value is not an array.
     */
    public function __construct(MarshallerInterface $marshaller, string $format = DateInterval::FORMAT_NANOSECONDS)
    {
        $this->fallbackFormat = $format;

        parent::__construct($marshaller);
    }

    public static function match(\ReflectionNamedType $type): bool
    {
        return !$type->isBuiltin() && Inheritance::extends($type->getName(), \DateInterval::class);
    }

    public static function makeRule(\ReflectionProperty $property): ?MarshallingRule
    {
        $type = $property->getType();

        if (!$type instanceof \ReflectionNamedType || !\is_a($type->getName(), \DateInterval::class, true)) {
            return null;
        }

        return $type->allowsNull()
            ? new MarshallingRule($property->getName(), NullableType::class, self::class)
            : new MarshallingRule($property->getName(), self::class);
    }

    public function serialize($value): ?array
    {
        $duration = match (true) {
            $value instanceof \DateInterval => DateInterval::toDuration($value),
            \is_int($value) => (new Duration())->setSeconds($value),
            \is_string($value) => (new Duration())->setSeconds((int) $value),
            \is_float($value) => (new Duration())
                ->setSeconds((int) $value)
                ->setNanos(($value * 1000000000) % 1000000000),
            default => throw new \InvalidArgumentException('Invalid value type.'),
        };

        return ['seconds' => $duration->getSeconds(), 'nanos' => $duration->getNanos()];
    }

    public function parse($value, $current): CarbonInterval
    {
        $seconds = \is_array($value) ? ($value['seconds'] ?? null) : null;
        $nanos = \is_array($value) ? ($value['nanos'] ?? null) : null;
        if ($seconds !== null && $nanos !== null) {
            // The highest precision is milliseconds either way.
            $value = $seconds * 1_000_000 + (int) \round($nanos / 1000);
            return DateInterval::parse($value, DateInterval::FORMAT_MICROSECONDS);
        }

        if ($value === null) {
            return CarbonInterval::create(0);
        }

        return DateInterval::parse($value, $this->fallbackFormat);
    }
}
