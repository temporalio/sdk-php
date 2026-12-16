<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Nexus\Unit\Handler;

use Temporal\Api\Common\V1\Payload;
use Temporal\Api\Common\V1\Payloads;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\DataConverter\EncodedValues;
use Temporal\Nexus\Exception\ErrorType;
use Temporal\Nexus\Exception\HandlerException;
use Temporal\Nexus\Exception\OperationException;
use Temporal\Nexus\Exception\RetryBehavior;
use Temporal\Nexus\Handler\Internal\ServiceDispatcher;
use Temporal\Nexus\Handler\OperationContext;
use Temporal\Nexus\Handler\OperationStartDetails;
use Temporal\Nexus\NexusOperationContext;
use Temporal\Tests\Nexus\Fixtures\Service\ThrowingGreetingService;
use Temporal\Tests\Nexus\Support\BindNexusService;
use Temporal\Tests\Nexus\Support\ExceptionAssertions;
use Temporal\Worker\Environment\Environment;
use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\TestCase;

#[CoversClass(ServiceDispatcher::class)]
final class ServiceDispatcherSerdeErrorsTest extends TestCase
{
    use BindNexusService;
    use ExceptionAssertions;

    public function testDeserializeFailureWrapsAsBadRequestHandlerException(): void
    {
        $e = $this->startSayHello1(self::failingDeserializeConverter());

        self::assertSame(
            'Failed deserializing input for GreetingServiceInterface/sayHello1 as string: Bad JSON',
            $e->getMessage(),
        );
        self::assertSame(ErrorType::BadRequest, $e->errorType);
        self::assertInstanceOf(\JsonException::class, $e->getPrevious());
    }

    public function testSerializeFailureWrapsAsInternalHandlerException(): void
    {
        $e = $this->startSayHello1(self::failingSerializeConverter());

        self::assertSame(
            'Failed serializing result for GreetingServiceInterface/sayHello1 as string: cannot serialize',
            $e->getMessage(),
        );
        self::assertSame(ErrorType::Internal, $e->errorType);
        self::assertInstanceOf(\RuntimeException::class, $e->getPrevious());
    }

    public function testOperationExceptionFromHandlerIsNotWrapped(): void
    {
        $converter = DataConverter::createDefault();
        $handler = self::newHandler(
            $converter,
            new ThrowingGreetingService(OperationException::failed('intentional business failure')),
        );

        $this->expectException(OperationException::class);
        $this->expectExceptionMessage('intentional business failure');

        $handler->startOperation(
            $this->newContext(),
            new OperationStartDetails(requestId: 'r1'),
            EncodedValues::fromValues(['anything'], $converter),
            null,
            new NexusOperationContext(),
        );
    }

    public function testHandlerExceptionFromHandlerIsNotDoubleWrapped(): void
    {
        $converter = DataConverter::createDefault();
        $handler = self::newHandler(
            $converter,
            new ThrowingGreetingService(HandlerException::create(
                ErrorType::Unauthorized,
                'no auth',
                retryBehavior: RetryBehavior::NonRetryable,
            )),
        );

        $e = self::assertThrown(HandlerException::class, fn() => $handler->startOperation(
            $this->newContext(),
            new OperationStartDetails(requestId: 'r1'),
            EncodedValues::fromValues(['anything'], $converter),
            null,
            new NexusOperationContext(),
        ));

        self::assertSame(ErrorType::Unauthorized, $e->errorType);
        self::assertSame('no auth', $e->getMessage());
        self::assertSame(RetryBehavior::NonRetryable, $e->retryBehavior);
    }

    private function startSayHello1(DataConverterInterface $converter): HandlerException
    {
        $handler = self::newHandler($converter, new ThrowingGreetingService());
        $payload = new Payload();
        $payload->setData('garbage');

        return self::assertThrown(HandlerException::class, fn() => $handler->startOperation(
            $this->newContext(),
            new OperationStartDetails(requestId: 'r1'),
            EncodedValues::fromPayloads(new Payloads(['payloads' => [$payload]]), $converter),
            null,
            new NexusOperationContext(),
        ));
    }

    private static function newHandler(DataConverterInterface $converter, ThrowingGreetingService $instance): ServiceDispatcher
    {
        return ServiceDispatcher::create(
            dataConverter: $converter,
            instances: [self::bindNexusService($instance)],
        );
    }

    private function newContext(): OperationContext
    {
        return new OperationContext(service: 'GreetingServiceInterface', operation: 'sayHello1', env: new Environment());
    }

    private static function failingDeserializeConverter(): DataConverterInterface
    {
        return new class implements DataConverterInterface {
            public function fromPayload(Payload $payload, mixed $type): mixed
            {
                throw new \JsonException('Bad JSON');
            }

            public function toPayload(mixed $value): Payload
            {
                $p = new Payload();
                $p->setData((string) $value);
                return $p;
            }
        };
    }

    private static function failingSerializeConverter(): DataConverterInterface
    {
        return new class implements DataConverterInterface {
            public function fromPayload(Payload $payload, mixed $type): mixed
            {
                return $payload->getData();
            }

            public function toPayload(mixed $value): Payload
            {
                throw new \RuntimeException('cannot serialize');
            }
        };
    }
}
