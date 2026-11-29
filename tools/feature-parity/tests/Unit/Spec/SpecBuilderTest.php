<?php

declare(strict_types=1);

namespace Temporal\FeatureParity\Tests\Unit\Spec;

use PHPUnit\Framework\TestCase;
use Temporal\FeatureParity\Spec\EnumValue;
use Temporal\FeatureParity\Spec\ProtoSource;
use Temporal\FeatureParity\Spec\SpecBuilder;
use Temporal\FeatureParity\Spec\SpecItem;

final class SpecBuilderTest extends TestCase
{
    public function testBuildsItemsInTraversalOrder(): void
    {
        $items = (new SpecBuilder())->build($this->image(), $this->source());

        self::assertSame(
            [
                'rpc WorkflowService.Start client',
                'rpc WorkflowService.Poll worker',
                'field workflowservice.v1.PollResponse.task worker',
                'field workflowservice.v1.WorkerTask.token worker',
                'field workflowservice.v1.PollRequest.task_queue worker',
                'field workflowservice.v1.PollRequest.shared worker',
                'field workflowservice.v1.Shared.value client',
                'field workflowservice.v1.StartResponse.run_id client',
                'field workflowservice.v1.StartResponse.shared client',
                'field workflowservice.v1.StartRequest.namespace client',
                'field workflowservice.v1.StartRequest.status client',
                'field workflowservice.v1.StartRequest.labels client',
                'field workflowservice.v1.StartRequest.started_at client',
                'field workflowservice.v1.StartRequest.nested_options client',
                'field workflowservice.v1.StartRequest.Options.mode client',
                'enum workflowservice.v1.StartRequest.Options.Mode.MODE_FAST_TRACK client',
                'enum enums.v1.Status.STATUS_RUNNING client',
            ],
            \array_map(
                static fn(SpecItem $item): string => $item->kind()->value . ' ' . $item->id . ($item->workerOnly ? ' worker' : ' client'),
                $items,
            ),
        );
    }

    public function testEnumValueHasShortForms(): void
    {
        $items = (new SpecBuilder())->build($this->image(), $this->source());
        $mode = \array_values(\array_filter($items, static fn(SpecItem $item): bool => $item instanceof EnumValue))[0];

        self::assertSame('StartRequest.Options.Mode', $mode->owner);
        self::assertSame(['FAST_TRACK', 'FastTrack'], $mode->shortForms);
    }

    public function testRejectsDuplicateItems(): void
    {
        $image = $this->image();
        $copy = $image['file'][1];
        $copy['package'] = 'temporal.api.copy.v1';
        $copy['messageType'] = [];
        $image['file'][] = $copy;
        $source = new ProtoSource(
            'fixture',
            'unused',
            '.temporal.api.',
            ['.temporal.api.workflowservice.v1.WorkflowService', '.temporal.api.copy.v1.WorkflowService'],
            ['Poll'],
        );

        $this->expectExceptionObject(new \InvalidArgumentException(
            'Duplicate spec items: WorkflowService.Start, WorkflowService.Poll',
        ));

        (new SpecBuilder())->build($image, $source);
    }

    private function image(): array
    {
        return \json_decode(\file_get_contents(__DIR__ . '/../../fixtures/image.json'), true, flags: \JSON_THROW_ON_ERROR);
    }

    private function source(): ProtoSource
    {
        return new ProtoSource('fixture', 'unused', '.temporal.api.', ['.temporal.api.workflowservice.v1.WorkflowService'], ['Poll']);
    }
}
