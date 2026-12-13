<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Marshaller\Type;

use Temporal\Internal\Marshaller\MarshallerInterface;
use Temporal\Internal\Marshaller\Type\CronType;

#[\Testo\Codecov\Covers(CronType::class)]
final class CronTypeTestCase
{
    private CronType $type;

    #[\Testo\Lifecycle\BeforeTest]
    protected function setUp(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $this->type = new CronType($marshaller);
    }

    #[\Testo\Test]
    public function testParseEmptyStringReturnsNull(): void
    {
        \Testo\Assert::null($this->type->parse('', null));
    }

    #[\Testo\Test]
    public function testParseValidCronString(): void
    {
        \Testo\Assert::same($this->type->parse('*/5 * * * *', null), '*/5 * * * *');
    }

    #[\Testo\Test]
    public function testParseNonStringThrows(): void
    {
        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('cron-like string');

        $this->type->parse(42, null);
    }

    #[\Testo\Test]
    public function testSerializeString(): void
    {
        \Testo\Assert::same($this->type->serialize('*/5 * * * *'), '*/5 * * * *');
    }

    #[\Testo\Test]
    public function testSerializeStringable(): void
    {
        $stringable = new class implements \Stringable {
            public function __toString(): string
            {
                return '0 0 * * *';
            }
        };

        \Testo\Assert::same($this->type->serialize($stringable), '0 0 * * *');
    }

    #[\Testo\Test]
    public function testSerializeInvalidTypeThrows(): void
    {
        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('cron-like string');

        $this->type->serialize(42);
    }
}
