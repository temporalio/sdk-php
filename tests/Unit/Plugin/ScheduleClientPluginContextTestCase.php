<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Plugin;

use Temporal\Client\ClientOptions;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\Plugin\ScheduleClientPluginContext;

#[\Testo\Filter\Group('unit', 'plugin')]
class ScheduleClientPluginContextTestCase
{
    #[\Testo\Test]
    public function testBuilderPattern(): void
    {
        $options = new ClientOptions();
        $context = new ScheduleClientPluginContext($options);

        \Testo\Assert::same($context->getClientOptions(), $options);
        \Testo\Assert::null($context->getDataConverter());
    }

    #[\Testo\Test]
    public function testSetters(): void
    {
        $context = new ScheduleClientPluginContext(new ClientOptions());
        $newOptions = new ClientOptions();
        $converter = \JMac\Testing\Double::for(DataConverterInterface::class);

        $result = $context
            ->setClientOptions($newOptions)
            ->setDataConverter($converter);

        \Testo\Assert::same($result, $context);
        \Testo\Assert::same($context->getClientOptions(), $newOptions);
        \Testo\Assert::same($context->getDataConverter(), $converter);
    }
}
