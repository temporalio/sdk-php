<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Workflow;

use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use React\Promise\Deferred;
use React\Promise\PromiseInterface;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Exception\Failure\NexusOperationFailure;
use Temporal\Interceptor\Header;
use Temporal\Internal\Marshaller\MarshallerInterface;
use Temporal\Internal\Workflow\NexusOperationStub;
use Temporal\Workflow\NexusOperationOptions;

use function React\Promise\set_rejection_handler;

#[CoversClass(NexusOperationStub::class)]
final class NexusOperationStubTestCase extends TestCase
{
    public function testStartHandshakeRejectionRejectsWithTheFailure(): void
    {
        $started = new Deferred();
        $result = new Deferred();
        $token = '';
        $handlePromise = $this->invokeHandleFromStarted($started->promise(), $result->promise(), $token);

        $failure = $this->makeFailure('start handshake failed');
        $started->reject($failure);
        $result->reject($failure);

        self::assertSame($failure, self::rejectionOf($handlePromise));
    }

    public function testStartHandshakeRejectionDoesNotLeakTheResultRejection(): void
    {
        $recorded = [];
        $previous = set_rejection_handler(static function (\Throwable $e) use (&$recorded): void {
            $recorded[] = $e;
        });

        try {
            $started = new Deferred();
            $result = new Deferred();
            $token = '';
            $handlePromise = $this->invokeHandleFromStarted($started->promise(), $result->promise(), $token);
            $handlePromise->then(null, static fn(): null => null);

            $started->reject($this->makeFailure('start handshake failed'));
            $result->reject($this->makeFailure('result never delivered'));

            unset($handlePromise, $started, $result);
            \gc_collect_cycles();

            self::assertSame([], $recorded);
        } finally {
            set_rejection_handler($previous);
        }
    }

    public static function invalidStarts(): iterable
    {
        $hint = "Call NexusOperationOptions::withEndpoint('your-endpoint') "
            . 'before passing options to newNexusServiceStub() or newUntypedNexusOperationStub().';

        yield 'no endpoint' => [
            NexusOperationOptions::new(),
            'someOp',
            'Nexus stub for this operation has no endpoint set. ' . $hint,
        ];
        yield 'no endpoint, service known' => [
            NexusOperationOptions::new()->withService('PaymentService'),
            'someOp',
            "Nexus stub for service 'PaymentService' has no endpoint set. " . $hint,
        ];
        yield 'no service' => [
            NexusOperationOptions::new()->withEndpoint('ep'),
            'someOp',
            'Nexus service is empty; call NexusOperationOptions::withService() '
            . 'or pass a #[Service]-annotated interface to newNexusServiceStub()',
        ];
        yield 'no operation name' => [
            NexusOperationOptions::new()->withEndpoint('ep')->withService('svc'),
            '',
            'Nexus operation name must be a non-empty string',
        ];
    }

    #[DataProvider('invalidStarts')]
    public function testStartRejectsInvalidTarget(NexusOperationOptions $options, string $operation, string $message): void
    {
        $stub = $this->makeStub($options);

        $this->expectException(\InvalidArgumentException::class);
        $this->expectExceptionMessage($message);

        $stub->start($operation);
    }

    public function testNormalizeFailureWrapsCanceledFailureWithKnownToken(): void
    {
        $deferred = new Deferred();
        $token = '';
        $normalized = $this->invokeNormalizeFailure($deferred->promise(), $token);

        $token = 'tok-async-1';
        $deferred->reject(new CanceledFailure('cancelled by caller'));

        $captured = self::rejectionOf($normalized);
        self::assertInstanceOf(NexusOperationFailure::class, $captured);
        self::assertSame('nexus operation cancelled', $captured->getOriginalMessage());
        self::assertSame('ep', $captured->getEndpoint());
        self::assertSame('svc', $captured->getService());
        self::assertSame('place-order', $captured->getOperation());
        self::assertSame('tok-async-1', $captured->getOperationToken());
        self::assertSame(0, $captured->getScheduledEventId());
        self::assertInstanceOf(CanceledFailure::class, $captured->getPrevious());
    }

    public function testNormalizeFailureWrapsGenericThrowable(): void
    {
        $deferred = new Deferred();
        $normalized = $this->invokeNormalizeFailure($deferred->promise());

        $original = new ApplicationFailure('boom', 'BoomType', false);
        $deferred->reject($original);

        $captured = self::rejectionOf($normalized);
        self::assertInstanceOf(NexusOperationFailure::class, $captured);
        self::assertSame('nexus operation completed unsuccessfully', $captured->getOriginalMessage());
        self::assertSame($original, $captured->getPrevious());
    }

    public function testNormalizeFailurePassesThroughExistingNexusOperationFailure(): void
    {
        $deferred = new Deferred();
        $normalized = $this->invokeNormalizeFailure($deferred->promise());

        $original = new NexusOperationFailure(
            message: 'handler returned error',
            scheduledEventId: 42,
            endpoint: 'wire-ep',
            service: 'wire-svc',
            operation: 'wire-op',
            operationToken: 'tok-123',
        );
        $deferred->reject($original);

        self::assertSame($original, self::rejectionOf($normalized));
    }

    public function testNormalizeFailurePassesThroughResolvedValue(): void
    {
        $deferred = new Deferred();
        $normalized = $this->invokeNormalizeFailure($deferred->promise());

        $received = null;
        $normalized->then(
            static function ($value) use (&$received): void {
                $received = $value;
            },
        );

        $deferred->resolve('payload');

        self::assertSame('payload', $received);
    }

    public function testGetOptionsReturnsTheStubOptions(): void
    {
        $options = NexusOperationOptions::new()->withEndpoint('ep')->withService('svc');
        $stub = $this->makeStub($options);

        self::assertSame($options, $stub->getOptions());
    }

    private static function rejectionOf(PromiseInterface $promise): ?\Throwable
    {
        $captured = null;
        $promise->then(
            null,
            static function (\Throwable $e) use (&$captured): void {
                $captured = $e;
            },
        );
        return $captured;
    }

    private function makeFailure(string $message): NexusOperationFailure
    {
        return new NexusOperationFailure(
            message: $message,
            scheduledEventId: 0,
            endpoint: 'ep',
            service: 'svc',
            operation: 'place-order',
            operationToken: '',
        );
    }

    private function invokeHandleFromStarted(
        PromiseInterface $startedPromise,
        PromiseInterface $resultPromise,
        string &$operationToken,
    ): PromiseInterface {
        $stub = $this->makeStub(
            NexusOperationOptions::new()->withEndpoint('ep')->withService('svc'),
        );

        $method = new \ReflectionMethod(NexusOperationStub::class, 'handleFromStarted');

        return $method->invokeArgs($stub, [$startedPromise, $resultPromise, null, &$operationToken]);
    }

    private function makeStub(NexusOperationOptions $options): NexusOperationStub
    {
        /** @var MarshallerInterface<array> $marshaller */
        $marshaller = $this->createStub(MarshallerInterface::class);
        return new NexusOperationStub(
            $marshaller,
            $options,
            Header::empty(),
        );
    }

    private function invokeNormalizeFailure(PromiseInterface $promise, string &$operationToken = ''): PromiseInterface
    {
        $stub = $this->makeStub(
            NexusOperationOptions::new()->withEndpoint('ep')->withService('svc'),
        );

        $method = new \ReflectionMethod(NexusOperationStub::class, 'normalizeFailure');

        return $method->invokeArgs($stub, [$promise, 'ep', 'svc', 'place-order', &$operationToken]);
    }
}
