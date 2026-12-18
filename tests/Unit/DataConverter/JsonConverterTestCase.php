<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Unit\DataConverter;

use Ramsey\Uuid\Uuid;
use Temporal\Client\WorkflowOptions;
use Temporal\Common\CronSchedule;
use Temporal\Common\MethodRetry;
use Temporal\Common\RetryOptions;
use Temporal\DataConverter\JsonConverter;
use Temporal\DataConverter\PayloadConverterInterface;
use Temporal\DataConverter\Type;
use Temporal\Tests\Unit\AbstractUnit;
use Temporal\Workflow\ChildWorkflowOptions;

/**
 * @group unit
 * @group data-converter
 */
class JsonConverterTestCase extends AbstractUnit
{
    protected function create(): PayloadConverterInterface
    {
        return new JsonConverter();
    }

    public function testUuidToPayload(): void
    {
        $converter = $this->create();

        $dto = Uuid::uuid4();

        $payload = $converter->toPayload($dto);

        $this->assertNotNull($payload);
        $this->assertSame(
            \json_encode((string)$dto),
            $payload->getData(),
        );
    }

    public function testNullFromPayload(): void
    {
        $converter = $this->create();
        $payload   = $converter->toPayload(null);

        $this->assertNotNull($payload);

        $value = $converter->fromPayload($payload, new Type(Type::TYPE_STRING, allowsNull: true));

        $this->assertNull($value);
    }

    public function testMergeWithKeepsRetryOptionsFromPayload(): void
    {
        $converter = $this->create();
        $payload = $converter->toPayload(RetryOptions::new()->withMaximumAttempts(3));

        $options = $converter->fromPayload($payload, new Type(RetryOptions::class));

        $this->assertSame(3, $options->mergeWith(new MethodRetry(maximumAttempts: 5))->maximumAttempts);
    }

    public function testMergeWithAppliesCronScheduleToWorkflowOptionsFromPayload(): void
    {
        $converter = $this->create();
        $payload = $converter->toPayload(WorkflowOptions::new());

        $options = $converter->fromPayload($payload, new Type(WorkflowOptions::class));

        $this->assertSame('0 * * * *', $options->mergeWith(null, new CronSchedule('0 * * * *'))->cronSchedule);
    }

    public function testMergeWithAppliesCronScheduleToChildWorkflowOptionsFromPayload(): void
    {
        $converter = $this->create();
        $payload = $converter->toPayload(ChildWorkflowOptions::new());

        $options = $converter->fromPayload($payload, new Type(ChildWorkflowOptions::class));

        $this->assertSame('0 * * * *', $options->mergeWith(null, new CronSchedule('0 * * * *'))->cronSchedule);
    }
}
