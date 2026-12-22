<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Common\Versioning;

/**
 * Represents the override of a worker's versioning behavior for a workflow execution.
 *
 * @since SDK 2.16.0
 * @since RoadRunner 2025.1.3
 *
 * @see \Temporal\Api\Workflow\V1\VersioningOverride
 */
final class VersioningOverride
{
    private function __construct(
        public readonly VersioningBehavior $behavior,
        public readonly ?WorkerDeploymentVersion $version = null,
    ) {}

    /**
     * The Workflow will be pinned to a specific deployment version.
     */
    public static function pinned(WorkerDeploymentVersion $version): self
    {
        return new self(
            VersioningBehavior::Pinned,
            $version,
        );
    }

    /**
     * The Workflow will auto-upgrade to the current deployment version on the next workflow task.
     */
    public static function autoUpgrade(): self
    {
        return new self(
            VersioningBehavior::AutoUpgrade,
        );
    }

    /**
     * @internal for internal use only
     */
    public function toProto(): \Temporal\Api\Workflow\V1\VersioningOverride
    {
        $value = new \Temporal\Api\Workflow\V1\VersioningOverride();

        if ($this->behavior === VersioningBehavior::Pinned) {
            $version = $this->version;
            \assert($version !== null);

            $value->setPinned(
                (new \Temporal\Api\Workflow\V1\VersioningOverride\PinnedOverride())
                    ->setBehavior(VersioningBehavior::Pinned->value)
                    ->setVersion(
                        (new \Temporal\Api\Deployment\V1\WorkerDeploymentVersion())
                            ->setBuildId($version->buildId)
                            ->setDeploymentName($version->deploymentName),
                    ),
            );
        } elseif ($this->behavior === VersioningBehavior::AutoUpgrade) {
            $value->setAutoUpgrade(true);
        }

        return $value;
    }
}
