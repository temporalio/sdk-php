<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Router;

use React\Promise\Deferred;
use Spiral\Attributes\AttributeReader;
use Temporal\Api\Common\V1\Payload;
use Temporal\DataConverter\BinaryConverter;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\NullConverter;
use Temporal\DataConverter\PayloadConverterInterface;
use Temporal\DataConverter\ProtoConverter;
use Temporal\DataConverter\ProtoJsonConverter;
use Temporal\DataConverter\RawValue;
use Temporal\DataConverter\Type;
use Temporal\Internal\Declaration\Reader\WorkflowReader;
use Temporal\Internal\Marshaller\MarshallerInterface;
use Temporal\Internal\Repository\ArrayRepository;
use Temporal\Internal\Transport\Router\GetWorkerInfo;
use Temporal\Plugin\PluginRegistry;
use Temporal\Tests\Unit\AbstractUnit;
use Temporal\Tests\Unit\Declaration\Fixture\SimpleWorkflow;
use Temporal\Tests\Unit\Declaration\Fixture\WorkflowWithDynamic;
use Temporal\Tests\Unit\Framework\Requests\GetWorkerInfo as GetWorkerInfoRequest;
use Temporal\Worker\ServiceCredentials;
use Temporal\Worker\WorkerInterface;
use Temporal\Worker\WorkerOptions;

final class GetWorkerInfoTestCase extends AbstractUnit
{
    #[\Testo\Test]
    public function testDynamicWorkflowFlagIsAdvertised(): void
    {
        $reader = new WorkflowReader(new AttributeReader());
        $worker = \JMac\Testing\Double::for(WorkerInterface::class);
        $options = WorkerOptions::new();

        $worker->allows('getID')->returns('test-queue');
        $worker->allows('getOptions')->returns($options);
        $worker->allows('getWorkflows')->returns([
            $reader->fromClass(WorkflowWithDynamic::class),
            $reader->fromClass(SimpleWorkflow::class),
        ]);
        $worker->allows('getActivities')->returns([]);

        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $marshaller->expects('marshal')->times(1)->with($options, \JMac\Testing\Matching\Argument::remaining())->returns([]);

        $router = new GetWorkerInfo(
            new ArrayRepository([$worker]),
            $marshaller,
            ServiceCredentials::create(),
            new PluginRegistry(),
        );
        $resolver = new Deferred();
        $response = null;
        $resolver->promise()->then(static function (EncodedValues $values) use (&$response): void {
            $response = $values->getValue(0);
        });

        $router->handle(new GetWorkerInfoRequest(), [], $resolver);

        \Testo\Assert::instanceOf($response, RawValue::class);
        $response = DataConverter::createDefault()->fromPayload(
            $response->getPayload(),
            Type::TYPE_ANY,
        );
        \Testo\Assert::same($response->Workflows[0]->dynamic, true);
        \Testo\Assert::same($response->Workflows[1]->dynamic, false);
    }

    #[\Testo\Test]
    public function testWorkerInfoStaysPlainUnderCustomConverter(): void
    {
        $worker = \JMac\Testing\Double::for(WorkerInterface::class);
        $worker->allows('getID')->returns('my-tq');
        $worker->allows('getOptions')->returns(WorkerOptions::new());
        $worker->allows('getWorkflows')->returns([]);
        $worker->allows('getActivities')->returns([]);

        $queues = new ArrayRepository();
        $queues->add($worker);

        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $marshaller->allows('marshal')->returns([]);

        $router = new GetWorkerInfo($queues, $marshaller, ServiceCredentials::create(), new PluginRegistry([]));

        $captured = null;
        $resolver = new Deferred();
        $resolver->promise()->then(static function ($value) use (&$captured): void {
            $captured = $value;
        });
        $router->handle(new GetWorkerInfoRequest(), [], $resolver);

        \Testo\Assert::instanceOf($captured, EncodedValues::class);

        $captured->setDataConverter(new DataConverter(
            new NullConverter(),
            new BinaryConverter(),
            new ProtoJsonConverter(),
            new ProtoConverter(),
            new EncryptEverythingConverter(),
        ));

        $payload = $captured->toPayloads()->getPayloads()[0];

        \Testo\Assert::same($payload->getMetadata()['encoding'], 'json/plain');
    }
}

final class EncryptEverythingConverter implements PayloadConverterInterface
{
    public function getEncodingType(): string
    {
        return 'binary/encrypted';
    }

    public function toPayload($value): ?Payload
    {
        return (new Payload())
            ->setMetadata(['encoding' => 'binary/encrypted'])
            ->setData('---' . \json_encode($value) . '---');
    }

    public function fromPayload(Payload $payload, Type $type): mixed
    {
        return \json_decode(\substr($payload->getData(), 3, -3), true);
    }
}
