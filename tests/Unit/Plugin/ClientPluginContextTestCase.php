<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Plugin;

use Temporal\Client\ClientOptions;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\Interceptor\WorkflowClientCallsInterceptor;
use Temporal\Interceptor\Trait\WorkflowClientCallsInterceptorTrait;
use Temporal\Plugin\ClientPluginContext;

#[\Testo\Filter\Group('unit', 'plugin')]
class ClientPluginContextTestCase
{
    #[\Testo\Test]
    public function testBuilderPattern(): void
    {
        $options = new ClientOptions();
        $context = new ClientPluginContext($options);

        \Testo\Assert::same($context->getClientOptions(), $options);
        \Testo\Assert::null($context->getDataConverter());
        \Testo\Assert::same($context->getInterceptors(), []);
    }

    #[\Testo\Test]
    public function testSetters(): void
    {
        $context = new ClientPluginContext(new ClientOptions());
        $newOptions = new ClientOptions();
        $converter = \JMac\Testing\Double::for(DataConverterInterface::class);

        $result = $context
            ->setClientOptions($newOptions)
            ->setDataConverter($converter);

        \Testo\Assert::same($result, $context);
        \Testo\Assert::same($context->getClientOptions(), $newOptions);
        \Testo\Assert::same($context->getDataConverter(), $converter);
    }

    #[\Testo\Test]
    public function testAddInterceptor(): void
    {
        $context = new ClientPluginContext(new ClientOptions());

        $interceptor = new class implements WorkflowClientCallsInterceptor {
            use WorkflowClientCallsInterceptorTrait;
        };
        $result = $context->addInterceptor($interceptor);

        \Testo\Assert::same($result, $context);
        \Testo\Assert::count($context->getInterceptors(), 1);
        \Testo\Assert::same($context->getInterceptors()[0], $interceptor);
    }

    #[\Testo\Test]
    public function testSetInterceptors(): void
    {
        $context = new ClientPluginContext(new ClientOptions());

        $interceptor = new class implements WorkflowClientCallsInterceptor {
            use WorkflowClientCallsInterceptorTrait;
        };
        $context->setInterceptors([$interceptor]);

        \Testo\Assert::count($context->getInterceptors(), 1);
    }
}
