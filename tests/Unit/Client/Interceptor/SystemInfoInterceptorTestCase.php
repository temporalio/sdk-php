<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Client\Interceptor;

use Temporal\Client\Common\ServerCapabilities;
use Temporal\Client\GRPC\ContextInterface;
use Temporal\Client\GRPC\ServiceClient;
use Temporal\Client\GRPC\StatusCode;
use Temporal\Client\Interceptor\SystemInfoInterceptor;
use Temporal\Exception\Client\ServiceClientException;

final class SystemInfoInterceptorTestCase
{
    private ServiceClient $serviceClient;
    private SystemInfoInterceptor $interceptor;

    #[\Testo\Lifecycle\BeforeTest]
    protected function setUp(): void
    {
        $this->serviceClient = \JMac\Testing\Double::for(ServiceClient::class);
        $this->interceptor = new SystemInfoInterceptor($this->serviceClient);
    }

    #[\Testo\Test]
    public function testWithoutCapabilities(): void
    {
        $this->serviceClient->expects('getServerCapabilities')->times(1)->returns(null);

        $this->interceptor->interceptCall(
            'foo',
            new \stdClass(),
            \JMac\Testing\Double::for(ContextInterface::class),
            fn () => new \stdClass()
        );
    }

    #[\Testo\Test]
    public function testWithCapabilities(): void
    {
        $this->serviceClient->expects('getServerCapabilities')->times(1)->returns(new ServerCapabilities());

        $this->interceptor->interceptCall(
            'foo',
            new \stdClass(),
            \JMac\Testing\Double::for(ContextInterface::class),
            fn () => new \stdClass()
        );
    }

    #[\Testo\Test]
    public function testServiceClientException(): void
    {
        $exception = $this->createException(StatusCode::UNKNOWN);

        $this->serviceClient->expects('getServerCapabilities')->times(1)->throws($exception);

        \Testo\Expect::exception(ServiceClientException::class);
        $this->interceptor->interceptCall(
            'foo',
            new \stdClass(),
            \JMac\Testing\Double::for(ContextInterface::class),
            fn () => new \stdClass()
        );
    }

    #[\Testo\Test]
    public function testDeprecatedClassExisting(): void
    {
        \Testo\Assert::true(\class_exists(\Temporal\Client\ServerCapabilities::class));
    }

    private function createException(int $code): ServiceClientException
    {
        return new class ($code) extends ServiceClientException {
            public function __construct(int $code)
            {
                $status = new \stdClass();
                $status->details = 'foo';
                $status->code = $code;

                parent::__construct($status);
            }
        };
    }
}
